let folderMode = localStorage.folderMode || "groups",
  prefabCategory = "",
  duplicatesOnly = false,
  pendingPlan = 0;
function projectStatus(p) {
  return (
    (p.open ? '<span class="live">● В Unity</span> ' : "") +
    (p.opened
      ? '<span class="opened" title="' +
        (p.estimate
          ? "Оценка по последнему состоянию сцены или журналам Unity"
          : "Время запуска Unity") +
        '">' +
        (p.estimate ? "≈ " : "") +
        date(p.opened) +
        "</span>"
      : "")
  );
}
function settingsBeta() {
  return `<label class="setting"><input type="checkbox" ${beta ? "checked" : ""} onchange="setBeta(this.checked)"> Показывать бета-версии пакетов VPM</label><p>Предварительные версии появятся в выборе версии и списке обновлений.</p>`;
}
function setBeta(state) {
  beta = state;
  localStorage.beta = beta ? "yes" : "no";
  if (!beta) for (let [k, v] of queue) if (v.includes("-")) queue.delete(k);
  render(true);
}

let inboxBusy = false,
  inboxQueued = localStorage.pendingIntake === "yes",
  inboxSeen = JSON.parse(localStorage.inboxSeen || "{}"),
  inboxLog = [],
  pendingInbox = "";
let seenRoots = "",
  checkedRoots = 0;
async function checkProjectFolders() {
  if (busy || Date.now() - checkedRoots < 12000) return;
  checkedRoots = Date.now();
  const paths = await api("inbox/projectlist");
  const existing = P.filter((p) =>
    lower(p.path).startsWith(lower(shelfDir) + "\\projects\\"),
  )
    .map((p) => lower(p.path))
    .sort();
  const signature = JSON.stringify(paths.map(lower).sort());
  if (signature !== JSON.stringify(existing)) {
    if (signature === seenRoots) {
      inboxQueued = true;
      localStorage.pendingIntake = "yes";
    }
    seenRoots = signature;
  } else seenRoots = "";
}
let stableSince = 0,
  waitingImport = "",
  processedImport = localStorage.processedImport || "",
  dropWaiting = false;
function logImports(rows) {
  if (!rows.length) return;
  const time = Date.now() / 1000;
  inboxLog = rows
    .map((x) => {
      const [action, ...rest] = x.split(" · ");
      return { action, name: rest.join(" · "), time };
    })
    .concat(inboxLog)
    .slice(0, 100);

  if ($("inboxLog")) $("inboxLog").innerHTML = logView();
  if ($("importResult")) $("importResult").textContent = rows[0];
  toast(rows.length === 1 ? rows[0] : "Импорт · " + rows.length + " записей");
  if (rows.some((x) => x.startsWith("Добавлен"))) {
    inboxQueued = true;
    localStorage.pendingIntake = "yes";
  }
}
async function receiveDrop(photos) {
  if (photos) {
    const slot = m.open && m.querySelector(".photoSlot");
    if (!slot) return toast("Для обложки открой карточку ассета");
    const files = [];
    for (let n = 0; n < photos; n++)
      files.push(
        await (
          await fetch("/dropimage/" + n, {
            headers: { "X-Shelf": String(D.when) },
          })
        ).blob(),
      );
    return addPhotos(+slot.dataset.id, files);
  }
  if (inboxBusy) {
    dropWaiting = true;
    return;
  }
  inboxBusy = true;
  dropWaiting = false;
  try {
    toast("Проверяю содержимое и дубли…");
    const rows = await api("dropped");
    logImports(rows);
  } finally {
    inboxBusy = false;
    if (dropWaiting) setTimeout(() => receiveDrop(0), 100);
    else pollInbox(true);
  }
}
async function readImport(force) {
  const files = await api("inbox/incoming"),
    stamp = JSON.stringify(files);
  if (!Object.keys(files).length) {
    waitingImport = "";
    if ($("intakeStatus")) $("intakeStatus").textContent = "";
    processedImport = localStorage.processedImport = "";
    return;
  }
  if (stamp !== waitingImport) {
    waitingImport = stamp;
    stableSince = Date.now();
    if ($("intakeStatus"))
      $("intakeStatus").textContent = "Жду окончания копирования…";
    setTimeout(() => pollInbox(force), 6100);
    return;
  }
  if (Date.now() - stableSince < 5800) return;
  if (!force && processedImport === stamp) {
    if ($("intakeStatus")) $("intakeStatus").textContent = "";
    return;
  }
  if ($("intakeStatus"))
    $("intakeStatus").textContent = "Проверяю содержимое Import…";
  const rows = await api("inbox/import");
  logImports(rows);
  if ($("intakeStatus")) $("intakeStatus").textContent = "";
  processedImport = localStorage.processedImport = stamp;
}
function inboxDialog() {
  dialog(
    "Импорт ассетов",
    `<div class="pickTop importZone">${icon("folder", 28)}<div class="space"><b>Перетащи пакет, архив или папку в окно</b><p>${esc(shelfDir)}\\Import · проверяется автоматически</p></div>${btn("Открыть Import", "api('inbox/open')", "folder")}</div>
 <p>Из Проводника Shelf копирует ассеты. Из Import переносит их в библиотеку по модели и типу. Дубли остаются на месте.</p>
 <div class="tools">${btn("Пакет или архив", "pickInbox('files')", "plus", "primary")}${btn("Папка с ассетом", "pickInbox('folder')", "folder")}${btn("Проверить сейчас", "pollInbox(true)", "sync")}</div><div id="importResult"></div><div id="intakeStatus"></div><div id="inboxLog">${logView()}</div>`,
  );
}
function logView() {
  if (!inboxLog.length) return "";
  return "<h3>За этот сеанс</h3>" + importEvents();
}
function importEvents() {
  return (
    inboxLog
      .map(
        (x) =>
          `<p><span class="pill">${esc(x.action)}</span> ${esc(x.name)} · ${date(x.time)}${x.delta ? " · " + (x.delta > 0 ? "+" : "−") + size(Math.abs(x.delta)) : ""}</p>`,
      )
      .join("") || "<p>Здесь появятся новые и изменённые файлы.</p>"
  );
}
async function pickInbox(kind) {
  if (inboxBusy) return toast("Идёт проверка входящих");
  inboxBusy = true;
  try {
    let result = await api("inbox/" + kind);
    if (result.length) logImports(result);
    if ($("importResult"))
      $("importResult").innerHTML = result
        .map((x) => "<p>" + esc(x) + "</p>")
        .join("");
  } finally {
    inboxBusy = false;
    pollInbox();
  }
}
async function pollInbox(force = false) {
  if (inboxBusy || !D?.when) return;
  inboxBusy = true;
  const status = (msg) => {
    if ($("intakeStatus")) $("intakeStatus").textContent = msg;
  };
  try {
    if (!busy && !indexingLibrary) {
      await checkProjectFolders();
      await readImport(force);
    }
    let next = await api("inbox/status"),
      stamp = JSON.stringify(next);
    if (stamp !== pendingInbox) {
      pendingInbox = stamp;
      status("Проверяю, что копирование завершено…");
      if (force) setTimeout(() => pollInbox(), 2000);
      return;
    }
    const changed = Object.keys(next).filter(
      (k) => String(next[k]) !== String(inboxSeen[k]),
    );
    if (changed.length || Object.keys(inboxSeen).some((k) => !(k in next))) {
      inboxQueued = true;
      localStorage.pendingIntake = "yes";
    }
    if (!inboxQueued) {
      if (force && !$("importResult")?.textContent) status("Изменений нет");
      return;
    }
    if (busy || indexingLibrary || (m.open && !$("inboxLog"))) {
      status("Файлы обнаружены. Обновлю после текущей операции.");
      return;
    }
    const rows = [...new Set([...Object.keys(next), ...Object.keys(inboxSeen)])]
      .filter((k) => String(next[k]) !== String(inboxSeen[k]))
      .map((k) => ({
        name: k,
        action: !next[k] ? "Убран" : inboxSeen[k] ? "Изменён" : "Добавлен",
        delta: (next[k]?.[0] || 0) - (inboxSeen[k]?.[0] || 0),
        time: Date.now() / 1000,
      }));
    status("Обновляю библиотеку…");
    if (!(await scan())) {
      status("Не удалось обновить. Повторю автоматически.");
      return;
    }
    inboxLog = rows.concat(inboxLog).slice(0, 100);

    localStorage.inboxSeen = stamp;
    inboxSeen = next;
    localStorage.pendingIntake = "no";
    inboxQueued = false;
    if ($("inboxLog")) $("inboxLog").innerHTML = logView();
    let summary = "Входящие · " + rows.length + " изменений";
    toast(summary);
    status(summary);
  } catch (e) {
    status(e.message);
    if (force) toast(e.message);
  } finally {
    inboxBusy = false;
    if (dropWaiting) setTimeout(() => receiveDrop(0), 100);
  }
}
const projectFrames = (i) => {
  let p = P[i],
    cover = coverUrl(i);
  if (p.world || localStorage["cover:" + p.path])
    return [{ img: cover, name: p.knownWorld || p.name }];
  let frames = p.avatars
    .map((a, j) => ({
      img: visibleAvatar(a) ? imageUrl(i, j) : "",
      name:
        (a.name || a.localName || "Аватар " + (j + 1)) +
        (a.version ? " · v" + a.version : ""),
    }))
    .filter((x) => x.img);
  frames.sort((a, b) => Number(b.img === cover) - Number(a.img === cover));
  return frames.length
    ? frames
    : [{ img: cover, name: p.avatars.find(visibleAvatar)?.name || p.name }];
};
function thumbFor(i) {
  let img = coverUrl(i);
  return `<span class="mini">${img ? `<img loading="lazy" src="${esc(img)}">` : icon(P[i].world ? "layers" : "user")}</span>`;
}
function rotateCard(el, step) {
  let i = +el.dataset.project,
    list = projectFrames(i),
    n = (Number(el.dataset.frame || 0) + step + list.length) % list.length;
  if (!list[n].img) return;
  el.dataset.frame = n;
  let img = el.querySelector(".poster img");
  if (img) img.src = list[n].img;
  el.querySelector(".caption p").textContent =
    list[n].name + " · Unity " + P[i].version;
  let counter = el.querySelector(".frameCount");
  if (counter) counter.textContent = n + 1 + " / " + list.length;
}
setInterval(() => {
  if (
    !document.hidden &&
    !m.open &&
    !matchMedia("(prefers-reduced-motion: reduce)").matches
  )
    for (let el of document.querySelectorAll("article[data-project]:hover"))
      if (el.querySelector(".frameCount")) rotateCard(el, 1);
}, 3500);
let picking = null;
m.addEventListener("close", () => {
  if (
    !m.open &&
    m.querySelector("#targetRows") &&
    !busy &&
    ["assets", "project", "fav", "avatars"].includes(mode)
  )
    render(true);
});
function choose(i, action = "add", fixed = null) {
  if (info(i).broken)
    return toast(
      "Этот файл не прошёл проверку целостности. Выбери другую версию.",
    );
  let r = info(i),
    bases = r.bases || [],
    targets = P.map((p, j) => {
      let fit = !bases.length || bases.includes(projectBase(p)),
        safe =
          p.assets &&
          fit &&
          !p.world &&
          !archived(p) &&
          !/\\(test[^\\]*|worlds)(\\|$)/i.test(p.path);
      return { p, j, fit, safe, found: !!installState(r.sha, j) };
    }).filter((x) => x.p.assets);
  let score = (x) =>
    Number(x.safe) * 100 +
    Number(x.fit) * 40 +
    Number(x.found) * 20 +
    Number(x.p.open) * 10 -
    Number(archived(x.p)) * 5;
  targets.sort(
    (a, b) =>
      score(b) - score(a) ||
      b.p.opened - a.p.opened ||
      coll.compare(a.p.name, b.p.name),
  );
  let first =
    fixed != null
      ? fixed
      : mode === "project" && P[pid]?.assets
        ? pid
        : (targets.find((x) => x.safe && (action === "add" || x.found))?.j ??
          targets.find((x) => x.safe)?.j);
  picking = {
    i,
    targets,
    selected: new Set(first == null ? [] : [first]),
    when: D.when,
  };
  priorityCheck(r.sha);
  let img = assetImg(i);
  dialog(
    action === "add"
      ? mode === "project"
        ? "Добавить ассет"
        : "Выбери проект"
      : fixed != null
        ? "Удаление · " + P[fixed].name
        : "Убрать из проекта",
    `<div class="pickTop"><span class="mini">${img ? `<img src="${esc(img)}">` : icon("box")}</span><div class="space"><b>${esc(r.title || pretty(i))}</b><p>${esc([r.version && "v" + r.version, size(A[i][2]), ...bases].filter(Boolean).join(" · "))}</p></div>${action === "add" ? '<input type="hidden" id="operation" value="add">' : '<select id="operation" onchange="pickMode()"><option value="bundle">Удалить · сохранить общие</option><option value="purge">Удалить весь пакет</option><option value="extended">Удалить с локальными ресурсами</option><option value="remove">Только неизменённые</option></select>'}</div>
 <div id="importTargets" ${fixed != null || (action === "add" && mode === "project" && first === pid) ? "hidden" : ""}><div class="tools"><input type="search" class="space" id="projectQuery" placeholder="Поиск по проекту, модели, пути…" oninput="drawTargets()"><select id="projectFilter" onchange="drawTargets()"><option value="work">Подходящие</option><option value="all">Все проекты</option><option value="full">Импортированы</option><option value="part">Частично</option><option value="picked">Выбранные</option></select></div>
 <div id="coverageHint"></div><div id="targetRows"></div><div id="gaps"></div><input id="target" type="hidden"><div class="tools"><span class="space" id="selection"></span>${btn("Выбрать все подходящие", "allTargets(true)", "plus")}${btn("Снять выбор", "allTargets(false)")}</div></div><div id="changes" aria-live="polite"></div>${action === "add" && mode === "project" && first === pid ? btn("Другой проект", "document.getElementById('importTargets').hidden=false;this.remove()", "folder") : ""}`,
  );
  $("operation").value = action;
  if (!targets.find((x) => x.j === first)?.safe)
    $("projectFilter").value = "all";
  pickMode();
}
function targetStamp(j) {
  const sha = info(picking.i).sha,
    state = installState(sha, j),
    row = coverageRow(sha, j);
  if (state === "full")
    return (
      '<span class="installState complete">' +
      installTick +
      "Импортировано</span>"
    );
  if (state === "part" || state === "conflict")
    return (
      '<span class="installState partial">' +
      (state === "conflict" ? "Повтор ID" : "Частично") +
      (row ? " · " + row[0] + " из " + census.packages[sha][0] : "") +
      "</span>"
    );
  if (coverageAvailable(sha, j)) return "<small>Не импортировано</small>";
  if (
    census?.failed?.includes(censusPaths[j]) ||
    census?.errors?.includes(sha) ||
    census?.failedWorker
  )
    return "<small>Не удалось проверить</small>";
  return state === "pending" ? "<small>Проверяем состав…</small>" : "";
}
function missingButton(j) {
  const sha = info(picking.i).sha,
    row = coverageRow(sha, j);
  if (!row || !["part", "conflict"].includes(installState(sha, j))) return "";
  return `<button class="missingLink" type="button" onclick="showGaps(${j})" title="Показать недостающие файлы · ${esc(P[j].name)}">${row[1] ? "Не хватает · " + row[1] : "Конфликты · " + row[2]}</button>`;
}
async function showGaps(j) {
  const panel = $("gaps"),
    sha = info(picking.i).sha;
  if (!panel) return;
  const request = String(j);
  if (panel.dataset.open === request) {
    panel.innerHTML = "";
    delete panel.dataset.open;
    return;
  }
  panel.dataset.open = request;
  panel.textContent = "Собираю список…";
  try {
    const data = await api("missing/" + sha + "/" + censusPaths[j]);
    if (!panel.isConnected || panel.dataset.open !== request) return;
    if (!data.rows || data.when !== census?.when) throw Error();
    const files = Object.values(JSON.parse(data.raw).files);
    panel.innerHTML = `<div class="row"><b class="space">${esc(P[j].name)}</b>${btn("Скрыть список", "showGaps(" + j + ")", "close", "", true)}</div><div class="gapList">${data.rows.map((ids, k) => (ids.length ? `<b>${k ? "Несколько файлов с одним ID" : "Не хватает"} · ${ids.length}</b>` + ids.map((id) => `<div>${esc(files[id])}</div>`).join("") : "")).join("")}</div>`;
  } catch {
    if (panel.dataset.open === request)
      panel.textContent = "Индекс обновляется. Повтори проверку.";
  }
}
function drawTargets() {
  if (!$("targetRows")) return;
  let { targets, selected } = picking,
    q = lower($("projectQuery").value),
    scope = $("projectFilter").value;
  const sha = info(picking.i).sha;
  let full = 0,
    partial = 0,
    checked = 0;
  for (const x of targets) {
    const state = installState(sha, x.j);
    if (state === "full") full++;
    if (state === "part" || state === "conflict") partial++;
    if (coverageAvailable(sha, x.j)) checked++;
  }
  $("coverageHint").textContent =
    census?.failedWorker || census?.errors?.includes(sha)
      ? "Не удалось проверить пакет"
      : checked
        ? "Проверено " +
          checked +
          " из " +
          targets.length +
          " · Полностью " +
          full +
          " · Частично " +
          partial
        : census?.checked < targets.length
          ? "Проверяем проекты · " + census.checked + " из " + targets.length
          : "Сверяем пакет с проектами…";
  picking.visible = targets.filter(
    (x) =>
      (scope === "work"
        ? x.safe
        : scope === "full"
          ? installState(sha, x.j) === "full"
          : scope === "part"
            ? ["part", "conflict"].includes(installState(sha, x.j))
            : scope === "picked"
              ? selected.has(x.j)
              : true) &&
      lower(
        [x.p.name, x.p.path, projectBase(x.p), x.p.version].join(" "),
      ).includes(q),
  );
  let top = $("targetRows").scrollTop;
  $("targetRows").innerHTML =
    picking.visible
      .map(
        ({ j, p, fit, safe, found }) =>
          `<div class="targetWrap"><label class="targetRow" title="${esc(p.path)}"><input type="${$("operation").value === "add" ? "checkbox" : "radio"}" name="choice" ${selected.has(j) ? "checked" : ""} onchange="toggleTarget(${j},this.checked)">${thumbFor(j)}<span class="space"><b>${esc(p.name)}</b>${targetStamp(j) || `<small>${esc([projectBase(p) || p.version, p.baseVersion, !fit ? "Другая модель" : !safe ? "Вне рабочего набора" : ""].filter(Boolean).join(" · "))}</small>`}</span>${p.open ? '<span class="live">● В Unity</span>' : ""}${missingButton(j) ? "" : `<small>${size(p.bytes)}</small>`}</label>${missingButton(j)}</div>`,
      )
      .join("") || "<p>Нет проектов по выбранному фильтру</p>";
  $("targetRows").scrollTop = top;
  $("selection").textContent = "Выбрано · " + selected.size;
}
function toggleTarget(j, on) {
  let s = picking.selected;
  if ($("operation").value !== "add") s.clear();
  if (on) s.add(j);
  else s.delete(j);
  pickMode();
}
function allTargets(on) {
  if (on && $("operation").value !== "add") return;
  if (on)
    for (let x of picking.visible) {
      if (x.safe) picking.selected.add(x.j);
    }
  else picking.selected.clear();
  pickMode();
}
function pickMode() {
  let { i, selected } = picking,
    op = $("operation").value;
  ++pendingPlan;
  if (op !== "add" && selected.size > 1) selected.clear();
  m.querySelector('[aria-label="Выбрать все подходящие"]').hidden =
    op !== "add";
  drawTargets();
  $("changes").innerHTML = "";
  if (selected.size === 1) {
    $("target").value = [...selected][0];
    previewPlan(i, op);
  } else if (selected.size)
    $("changes").innerHTML = btn(
      "Проверить проекты · " + selected.size,
      "reviewTargets()",
      "sync",
      "primary",
    );
}
async function reviewTargets() {
  let state = picking,
    { i, selected } = state,
    box = $("changes"),
    seq = ++pendingPlan,
    ready = [],
    reports = [],
    code = false;
  for (let j of selected) {
    if (seq !== pendingPlan || !box.isConnected || state.when !== D.when)
      return;
    box.textContent =
      "Проверяю " +
      P[j].name +
      " · " +
      (reports.length + 1) +
      " / " +
      selected.size;
    try {
      let plan = await api("plan/" + i + "/" + j + "/add"),
        n = plan.rows.filter((x) => x.status === "add").length;
      let ok = n && !plan.blocked;
      if (ok) {
        ready.push({ j, token: plan.token });
        code ||= plan.scripts;
      }
      reports.push(
        `<p>${esc(P[j].name)} · ${ok ? "добавить " + n : esc(plan.editorError || (plan.blocked ? "конфликт · пропуск" : "уже установлено"))}</p>`,
      );
    } catch (e) {
      reports.push("<p>" + esc(P[j].name + " · " + e.message) + "</p>");
    }
  }
  if (seq !== pendingPlan || !box.isConnected) return;
  box.innerHTML = `<div class="checks">${reports.join("")}</div>${code ? '<p class="issue">Пакет содержит код. Unity может запустить его после импорта.</p>' : ""}${ready.length ? '<button id="doBatch" class="primary">Добавить в проекты · ' + ready.length + "</button>" : ""}`;
  if (ready.length)
    $("doBatch").onclick = async () => {
      if (busy || state.when !== D.when)
        return toast("Дождись обновления и повтори проверку");
      m.close();
      busy = true;
      $("refresh").disabled = true;
      let bar = $("progress"),
        results = [],
        stop = false;
      bar.hidden = false;
      try {
        for (let { j, token } of ready) {
          if (stop) break;
          bar.innerHTML =
            esc(
              "Добавляю · " +
                P[j].name +
                " · " +
                (results.length + 1) +
                " / " +
                ready.length,
            ) + ' <button id="stopImport">Остановить после проекта</button>';
          $("stopImport").onclick = () => {
            stop = true;
          };
          try {
            let res = await api("transfer/" + i + "/" + j + "/add/" + token);
            results.push(P[j].name + " · добавлено " + res.count);
          } catch (e) {
            results.push(P[j].name + " · " + e.message);
            break;
          }
        }
      } finally {
        busy = false;
        bar.hidden = true;
        $("refresh").disabled = false;
      }
      await scan();
      dialog(
        "Импорт · " + results.length + " из " + ready.length,
        results.map((x) => "<p>" + esc(x) + "</p>").join("") +
          "<p>Откат доступен в истории каждого проекта.</p>",
      );
    };
}
function checkFolder(i) {
  previewPlan(i, "folder");
}
function importPreview(box, i, j, op, plan, seq) {
  const entries = (k) => plan.rows.filter((x) => x.status === k);
  const added = entries("add").length,
    changed = entries("changed").length,
    replaced = entries("replace").length;
  const review = op === "replace",
    blocked = plan.blocked;
  const present = entries("same").length + changed + replaced;
  const installed = present > 0 && !added && !blocked;
  const state = installed ? "full" : present ? "part" : "none";
  const sha = info(i).sha;
  if (sha) {
    const key = sha + "|" + P[j].path;
    if (!blocked) verifiedInstalls.set(key, state);
    drawTargets();
  }
  const retry = btn(
    "Проверить снова",
    "previewPlan(" + i + "," + JSON.stringify(op) + ")",
    "sync",
  );
  const same = installed && !changed && !replaced;
  const message = blocked
    ? "Проверь конфликты"
    : installed
      ? "Импортировано"
      : present
        ? "Установлено частично"
        : added
          ? "Готово к импорту"
          : "Нет файлов для импорта";
  const description = blocked
    ? ""
    : review && same
      ? "Проверено заново. Обновлять нечего."
      : review && replaced
        ? "Замена перезапишет локальные правки. Оригиналы останутся в истории."
        : changed
          ? "Отличаются · " +
            changed +
            (added ? " · При добавлении сохраним правки" : "")
          : added
            ? "Добавить · " + added
            : "";
  const remove = present
    ? '<button id="removeInstalled" class="danger">' +
      icon("trash", 16) +
      "Удалить из проекта</button>"
    : "";
  const reimport =
    '<button id="replaceLocal" class="primary">' +
    icon("sync", 16) +
    "Переимпортировать</button>";
  const commit = (label) =>
    '<button class="primary" id="commitTransfer">' +
    icon(replaced ? "sync" : "plus", 16) +
    label +
    "</button>";
  const back = '<button id="keepLocal">Назад</button>';
  let actions = blocked
    ? (review ? back : "") + retry
    : review
      ? replaced || added
        ? back + commit(replaced ? "Подтвердить замену" : "Добавить в проект")
        : remove + reimport
      : installed
        ? remove + reimport
        : added
          ? remove +
            (changed ? '<button id="replaceLocal">Сравнить</button>' : "") +
            commit("Добавить в проект")
          : retry;
  const diff = plan.rows
    .filter(
      (r) =>
        ["used", "conflict"].includes(r.status) ||
        (review && ["replace", "add"].includes(r.status)),
    )
    .map((r) => {
      const label = {
        replace: "Заменить",
        add: "Добавить",
        used: "Используется",
        conflict: "Конфликт",
      }[r.status];
      const name = r.path.split("/").pop();
      const bytes =
        r.oldBytes != null
          ? size(r.oldBytes) + " → " + size(r.newBytes)
          : size(r.size);
      return `<div class="importDiffRow"><span class="delta-${r.status}">${label}</span><div class="space"><b>${esc(name)}</b><small>${esc(r.path.slice(0, -name.length))}</small>${r.line ? `<details><summary>Первое отличие · строка ${r.line}</summary><code>− ${esc(r.beforeLine || "∅")}</code><code>+ ${esc(r.afterLine || "∅")}</code></details>` : ""}${(r.refs || []).map((x) => "<small>" + esc(x.path) + "</small>").join("")}</div><small>${bytes}</small></div>`;
    })
    .join("");
  box.innerHTML = `<div class="importBar"><div class="space"><b>${esc(P[j].name)}</b><div class="installState ${installed ? "complete" : ""}">${installed ? installTick : ""}${message}</div></div><div class="importActions">${actions}</div></div>
 ${
   added && present && !review
     ? '<details class="gapList"><summary>Не хватает · ' +
       added +
       "</summary>" +
       entries("add")
         .map((x) => "<div>" + esc(x.path) + "</div>")
         .join("") +
       "</details>"
     : ""
 }
 ${description ? "<p>" + description + "</p>" : ""}
 ${plan.editorError ? statusLine(plan) : ""}
 ${plan.scripts && !same ? '<p class="issue">Пакет содержит код. Unity может запустить его после импорта.</p>' : ""}
 ${diff ? `<div class="importDiff">${diff}</div>` : ""}`;
  const valid = () =>
    seq === pendingPlan &&
    box.isConnected &&
    picking.when === D.when &&
    picking.selected.size === 1 &&
    picking.selected.has(j) &&
    !busy;
  const bind = (id, fn) => {
    const el = box.querySelector("#" + id);
    if (el)
      el.onclick = () =>
        valid() ? fn() : toast("Проект обновляется. Повтори выбор проекта.");
  };
  bind("keepLocal", () => previewPlan(i, "add"));
  bind("replaceLocal", () => previewPlan(i, "replace"));
  bind("removeInstalled", () => choose(i, "bundle", j));
  bind("commitTransfer", () => applyPlan(i, j, op, plan.token));
}
async function previewPlan(i, op) {
  const j = +$("target").value,
    changes = $("changes"),
    seq = ++pendingPlan;
  changes.innerHTML = [
    "folder",
    "remove",
    "bundle",
    "purge",
    "extended",
  ].includes(op)
    ? "<p>Проверяю сцены, префабы, контроллеры и несохранённые ссылки. На большом проекте это может занять около минуты…</p>"
    : "<p>Ищу совпадающие файлы в проекте…</p>";
  try {
    let plan;
    for (let n = 0; n < 12; n++) {
      if (seq !== pendingPlan || !changes.isConnected) return;
      try {
        plan = await api("plan/" + i + "/" + j + "/" + op);
        break;
      } catch (e) {
        if (!e.message.includes("уже выполняется") || n === 11) throw e;
        await new Promise((r) => setTimeout(r, 500));
      }
    }
    if (seq !== pendingPlan || !changes.isConnected) return;
    if (op === "add" || op === "replace")
      return importPreview(changes, i, j, op, plan, seq);
    let names = {
      add: "Добавить",
      replace: "Заменить содержимое",
      remove: "Убрать из проекта",
      shared: "Используются другими файлами · остаются",
      changed: "Локальные изменения · сохранить",
      conflict: "Конфликт файлов",
      used: "Найдены внешние ссылки",
    };
    let jobs = plan.rows.filter((x) =>
        ["add", "replace", "remove"].includes(x.status),
      ),
      disable = plan.blocked || !jobs.length;
    let warning = plan.blocked
      ? "Устрани отмеченные конфликты и повтори проверку. Файлы не изменены."
      : !jobs.length
        ? "Изменений нет."
        : op === "folder"
          ? "Будут удалены папка и всё её содержимое. Откат доступен в истории."
          : "Shelf сохранит оригиналы для отката. Пустые папки останутся.";
    let force = op === "purge" || op === "extended",
      modified = jobs.filter((x) => x.modified).length,
      impact = plan.impact || [];
    let confirmRisk = (op === "folder" || force || modified > 0) && !disable;
    let summary =
      op === "folder"
        ? "<p class=issue>" + esc(plan.package) + "</p>"
        : plan.internal == null
          ? ""
          : `<div class="impact"><b>Внутренние связи · ${plan.internal}</b><p>Связи внутри пакета не мешают удалению. Учитываются файлы и метаданные с GUID из пакета. ${op === "extended" ? "Также выбраны связанные локальные ресурсы из папки пакета · " + jobs.filter((x) => x.extra).length : "Сторонние дополнения остаются."}</p>${modified ? `<p class="issue">Среди удаляемых файлов есть локальные изменения · ${modified}. Оригиналы попадут в историю.</p>` : ""}${impact.length ? `<details open><summary>${force ? "Могут потерять ссылки" : "Защищённые внешние ссылки"} · ${impact.length}</summary><div>${impact.map((x) => `<p>${esc(x)}</p>`).join("")}</div></details>` : "<p>Прямых внешних ссылок не обнаружено.</p>"}<p>Проверяются текстовые GUID и состояние редактора. Загрузка из кода и двоичные ссылки могут остаться незамеченными.</p></div>`;
    changes.innerHTML = `${statusLine(plan)}${summary}<h3>Изменения · ${esc(P[j].name)}</h3><div class="tools">${Object.entries(
      names,
    )
      .map(([k, label]) => {
        let rows = plan.rows.filter((x) => x.status === k);
        return rows.length
          ? `<details class="change ${k}" ${["used", "conflict", "shared"].includes(k) || rows.some((x) => x.risk) ? "open" : ""}><summary>${esc(label)} · ${rows.length} · ${size(rows.reduce((n, x) => n + x.size, 0))}</summary><div>${rows.map((x) => dependencyRow(x, j)).join("")}</div></details>`
          : "";
      })
      .join(
        "",
      )}</div><p>${warning}</p>${plan.scripts ? "<p>Содержит код. После импорта Unity может выполнить скрипты. Проверь источник.</p>" : ""}${confirmRisk ? `<label class="risk"><input type="checkbox" id="acceptRisk"> Подтверждаю удаление${modified ? " локальных правок" : ""}${force && impact.length ? " с разрывом внешних ссылок" : ""}</label>` : ""}<div class="tools"><button id="commitTransfer" class="primary" ${disable || confirmRisk ? "disabled" : ""}>Удалить из проекта · ${jobs.length}</button>${btn("Проверить заново", "previewPlan(" + i + ',"' + op + '")', "sync") + btn("Отмена", "m.close()")}</div>`;
    if (confirmRisk)
      $("acceptRisk").onchange = (e) =>
        ($("commitTransfer").disabled = !e.target.checked);
    $("commitTransfer").onclick = () => applyPlan(i, j, op, plan.token);
  } catch (e) {
    if (seq === pendingPlan)
      changes.innerHTML =
        "<p>" +
        esc(e.message) +
        "</p>" +
        btn(
          "Повторить проверку",
          "previewPlan(" + i + "," + JSON.stringify(op) + ")",
          "sync",
        );
  }
}
async function applyPlan(i, j, op, token) {
  if (busy) return toast("Дождись завершения текущей операции");
  busy = true;
  $("refresh").disabled = true;
  m.close();
  let bar = $("progress");
  bar.hidden = false;
  bar.textContent = "Повторная сверка и применение изменений…";
  let result,
    error,
    project = P[j].path;
  try {
    result =
      op === "undo"
        ? await api("undo/" + j + "/0/" + i + "/" + token)
        : await api("transfer/" + i + "/" + j + "/" + op + "/" + token);
  } catch (e) {
    error = e.message;
  } finally {
    busy = false;
    bar.hidden = true;
    $("refresh").disabled = false;
  }
  if (result) await scan();
  dialog(
    error ? "Операция остановлена" : "Изменения применены",
    error
      ? "<p>" + esc(error) + "</p>"
      : `<p>Файлов · ${result.count}</p><p>Журнал и сохранённые оригиналы</p><p>${esc(result.log)}</p>${btn("Откатить изменения", "undoPlan(" + P.findIndex((p) => p.path === project) + ",'" + result.id + "')", "clock")}`,
  );
}
function statusLine(plan) {
  return (
    (plan.opened ? '<p class="live">● Проект открыт · Unity</p>' : "") +
    (plan.editorError
      ? '<p class="issue">' +
        esc(plan.editorError) +
        (plan.editorError.includes("папк")
          ? "</p>"
          : " Для работы без закрытия нужен активный UniCli в этом проекте.</p>")
      : "")
  );
}
function dependencyRow(x, j) {
  const reveal = (r) =>
    r.line
      ? btn(
          "Показать файл",
          "api('revealref/" +
            j +
            "/0/" +
            Array.from(new TextEncoder().encode(r.path), (b) =>
              b.toString(16).padStart(2, "0"),
            ).join("") +
            "')",
          "folder",
          "",
          true,
        )
      : "";
  return `<section class="ref"><b>${esc(x.path)}</b>${x.extra ? ' <span class="pill">Локальный ресурс вне пакета</span>' : ""}${x.modified ? ' <span class="pill">Изменён</span>' : ""}${(x.refs || []).map((r) => `<p>↳ ${r.indirect ? "Через общий файл · " : ""}${esc(r.path)} ${r.line ? " · строка " + r.line : ""} <span class="pill">${esc(r.field)}</span> ${reveal(r)}</p>`).join("")}</section>`;
}
const labels = {
  single: "Удаление файла",
  folder: "Удаление папки",
  add: "Импорт",
  replace: "Обновление",
  bundle: "Удаление пакета",
  purge: "Полное удаление",
  extended: "Удаление с локальными ресурсами",
  remove: "Удаление",
  undo: "Откат",
};
async function changesFor(j) {
  const rows = await api("changes/" + j);
  dialog(
    "История изменений · " + P[j].name,
    rows.length
      ? rows
          .map(
            (r) =>
              `<div class="line"><div class="space"><b>${esc(base(r.package))}</b><p>${labels[r.mode]} · ${date(r.when)} · файлов ${r.count}</p></div>${r.undone ? "Отменено" : btn("Откатить", "undoPlan(" + j + ",'" + r.id + "')", "clock")}</div>`,
          )
          .join("")
      : "<p>Здесь появятся импорты, обновления и удаления из Shelf с возможностью отката.</p>",
  );
}
async function undoPlan(j, id) {
  if (!P[j]) return toast("Открой историю нужного проекта");
  dialog("Проверяю откат", '<p id="restoreCheck">Сверяю файлы и ссылки…</p>');
  const el = $("restoreCheck");
  try {
    const plan = await api("undoplan/" + j + "/0/" + id);
    if (!el.isConnected) return;
    const actions = {
      remove: "Удалить добавленные",
      add: "Восстановить удалённые",
      replace: "Вернуть предыдущие версии",
      conflict: "Файлы изменились после операции",
      used: "Используются в проекте",
    };
    dialog(
      "Откат · " + P[j].name,
      `<p>${esc(base(plan.package))}</p>${statusLine(plan)}${Object.entries(
        actions,
      )
        .map(([k, label]) => {
          let rows = plan.rows.filter((x) => x.status === k);
          return rows.length
            ? `<details open class="change ${k}"><summary>${label} · ${rows.length}</summary><div>${rows.map((x) => dependencyRow(x, j)).join("")}</div></details>`
            : "";
        })
        .join(
          "",
        )}<p>${plan.blocked ? "Откат заблокирован. Проверь ссылки и локальные правки." : "Текущие файлы сохранятся в истории. Пустые папки останутся."} ${plan.scripts ? "Unity может выполнить код из восстановленных файлов." : ""}</p><div class="tools">${plan.blocked ? "" : btn("Подтвердить откат", "applyPlan('" + id + "'," + j + ",'undo','" + plan.token + "')", "clock", "primary")}${btn("К истории", "changesFor(" + j + ")")}</div>`,
    );
  } catch (e) {
    if (el.isConnected) el.textContent = e.message;
  }
}
function describePrefab(i) {
  let path = A[i][0].split("\\Assets\\").pop(),
    parts = path.split("\\"),
    src = prefabSources(i),
    r = src[0]?.row || {},
    cat = category(r),
    key = parts.length === 1 ? "Корень Assets" : parts[0],
    localIndex = src.length ? pathIndex.get(src[0].path) : null;
  if (/ZepAssets.*Bonk/i.test(path)) {
    key = "Bonk! · Zepwlert";
    cat = "Эффекты";
  } else if (isPaw(path)) {
    key = "NardoPaws · TwistDGN";
    cat = "Аксессуары";
  } else if (/Drowsy.s Stuff/i.test(path)) {
    let root = parts.findIndex((x) => /Drowsy.s Stuff/i.test(x));
    key = "DrowsyFirefox · " + (parts[root + 1] || "Другие");
    cat = "Системы";
  } else if (parts.includes("Dragon")) {
    key = "Dragon · Nardoragon";
    cat = "Аватары";
  } else if (/_PoiyomiShaders|lilToon/i.test(path)) {
    cat = "Шейдеры";
  } else if (/^\d\d[_ -]/.test(key) && parts.length > 2) {
    key = /^(prefabs|models|textures|assets)$/i.test(parts[1])
      ? parts[0] + " · " + parts[1]
      : parts[1];
  }
  if (!cat)
    cat = /cloth|outfit/i.test(path)
      ? "Одежда"
      : /FX|effect|particle/i.test(path)
        ? "Эффекты"
        : /SPS|System|JaS/i.test(path)
          ? "Системы"
          : /avatar|Nardo|nova|rexouium/i.test(path)
            ? "Аватары"
            : "Разное";
  return { i, key, cat, localIndex };
}
let pathIndex = new Map();
let prefabSort = "size",
  prefabDir = -1;
async function prefabFilter(key, b) {
  const p = P[pid];
  if (b && (!p.audit || (key === "unused" && !p.audit.deep))) {
    b.disabled = true;
    b.textContent = "Проверяю сцены…";
    try {
      const audit = p.audit || (await api("usage/" + pid));
      if (P[pid] !== p) return;
      if (key === "unused" && audit.unused.length) {
        b.textContent = "Проверяю другие ресурсы…";
        const refs = new Set(
          await work(
            "other_refs",
            { targets: audit.unused.map((i) => p.ids[i]) },
            pid,
          ),
        );
        audit.unused = audit.unused.filter((i) => !refs.has(p.ids[i]));
        audit.deep = true;
      }
      p.audit = audit;
    } finally {
      b.disabled = false;
      if (b.isConnected) render(true);
    }
  }
  if (P[pid] !== p || mode !== "project" || tab !== 1) return;
  duplicatesOnly = key === "duplicates";
  assetKind = duplicatesOnly ? "Префаб" : key;
  page = 0;
  prefabCategory = "";
  q.value = "";
  render(true);
}
function prefabView(p, list) {
  let hashes = new Map();
  for (let i of p.prefabIds || []) {
    let h = p.hashes?.[i];
    if (h) {
      let a = hashes.get(h) || [];
      a.push(i);
      hashes.set(h, a);
    }
  }
  let dups = [...hashes.values()].filter((a) => a.length > 1),
    ids = new Set(dups.flat()),
    waste = dups.reduce((n, a) => n + (a.length - 1) * A[a[0]][2], 0);
  if (duplicatesOnly) {
    const matches = new Set(list.map((j) => p.hashes[j]));
    list = dups.filter((group) => matches.has(p.hashes[group[0]])).flat();
  }
  let rows = list.map(describePrefab),
    categories = uniq(rows.map((r) => r.cat)).sort();
  rows = rows.filter(
    (r) =>
      (duplicatesOnly || !prefabCategory || prefabCategory === r.cat) &&
      (!duplicatesOnly || ids.has(r.i)),
  );
  let grouped = new Map();
  for (let r of rows) {
    let key = duplicatesOnly
      ? "Идентичные файлы · " + p.hashes[r.i].slice(0, 10)
      : r.key;
    if (!grouped.has(key)) grouped.set(key, []);
    grouped.get(key).push(r);
  }
  let sum = (arr) => size(arr.reduce((n, r) => n + A[r.i][2], 0));
  const flat = folderMode === "flat" || duplicatesOnly;
  const field = flat && prefabSort === "count" ? "size" : prefabSort;
  const bytes = (arr) => arr.reduce((t, r) => t + A[r.i][2], 0);
  let groups = [...grouped].sort(
    ([a, x], [b, y]) =>
      prefabDir *
      (field === "size"
        ? bytes(x) - bytes(y)
        : field === "count"
          ? x.length - y.length
          : coll.compare(a, b)),
  );
  if (!duplicatesOnly)
    rows.sort(
      (a, b) =>
        prefabDir *
        (field === "name"
          ? coll.compare(base(A[a.i][0]), base(A[b.i][0]))
          : A[a.i][2] - A[b.i][2]),
    );
  const sorts = `<div class="sortLine">${[["name", "Название"], ...(!flat ? [["count", "Количество"]] : []), ["size", "Размер"]].map(([key, title]) => btn(title, `prefabDir=prefabSort==='${key}'?-prefabDir:${key === "name" ? 1 : -1};prefabSort='${key}';page=0;render(true)`, field === key ? (prefabDir > 0 ? "up" : "down") : "", field === key ? "on" : "")).join("")}</div>`;
  let actions = `<div class="panel summaryStats"><div><b>${rows.length}</b><p>Префабов</p></div><div><b>${sum(rows)}</b><p>Размер выборки</p></div><div><b>${groups.length}</b><p>Групп</p></div><div><b>${dups.length} · ${waste ? size(waste) : "0 Б"}</b><p>Группы дублей · лишний объём</p></div></div><div class="tools">${duplicatesOnly ? "" : selector(categories, prefabCategory, "prefabCategory", "Все категории")}<div class="space"></div>${["groups", "flat"].map((k, j) => btn(j ? "Все подряд" : "По папкам", 'folderMode=localStorage.folderMode="' + k + '";page=0;render()', j ? "list" : "folder", folderMode === k ? "on" : "")).join("")}</div>`;
  if (duplicatesOnly)
    return (
      actions.split('<div class="tools">')[0] +
      groups
        .map(
          ([k, a], j) =>
            `<h3>Группа ${j + 1} · ${a.length} файла · ${sum(a)}</h3>${a.map((x) => file(x.i)).join("")}`,
        )
        .join("") +
      (groups.length ? "" : empty())
    );
  actions += sorts;
  if (flat) return actions + files(rows.map((x) => x.i));
  let html = groups
    .map(([name, arr], j) => {
      let indices = uniq(arr.map((x) => x.localIndex)),
        types = uniq(arr.map((x) => x.cat)),
        head = indices[0],
        img = name.startsWith("Bonk!")
          ? preview(remote("bonk").pic)
          : name.startsWith("NardoPaws")
            ? preview(remote("twistpaws").pic)
            : head != null
              ? assetImg(head)
              : assetImg(arr[0].i);
      return `<details class="prefabGroup" ontoggle="fillFolder(this,${j})"><summary><div class="thumb">${img ? '<img loading="lazy" src="' + esc(img) + '">' : icon("folder")}</div><div class="space cut"><b>${esc(name)}</b><p class="cut">${esc(types.join(" · "))}</p></div><span>${arr.length} шт.</span><small>${sum(arr)}</small><span class="arrow">⌄</span></summary><div></div></details>`;
    })
    .join("");
  window.folderDialog = (j) => {
    let dirs = new Map(
      groups[j][1]
        .map((x) => [A[x.i][0].split("\\").slice(0, -1).join("\\"), x.i])
        .filter(
          ([d]) => d.toLowerCase() !== (P[pid].path + "\\Assets").toLowerCase(),
        ),
    );
    dialog(
      "Удаление папки",
      `<p>Выбери папку на диске. Проверим всё содержимое, включая вложенные папки, материалы и скрипты. При внешних ссылках удаление заблокировано.</p><div class="checks">${[...dirs].map(([d, i]) => btn(d.slice(P[pid].path.length + 1), "checkFolder(" + i + ")", "folder")).join("") || "Корневую Assets удалять нельзя"}</div><input type="hidden" id="target" value="${pid}"><div id="changes"></div>`,
    );
  };
  window.fillFolder = (el, j) => {
    if (!el.open || el.lastElementChild.childElementCount) return;
    let arr = groups[j][1],
      sources = [
        ...new Set(arr.map((x) => x.localIndex).filter((x) => x != null)),
      ];
    if (groups[j][0].includes("DrowsyFirefox")) {
      const jas = /JaS/i.test(groups[j][0]);
      sources = [...pathIndex.values()].filter(
        (i) =>
          info(i).author === "DrowsyFirefox" &&
          info(i).bases.includes(projectBase(p)) &&
          /^(JaS|Dracky|Tappy)/i.test(base(A[i][0])) === jas,
      );
    }
    el.lastElementChild.innerHTML =
      '<div class="tools">' +
      btn("Удалить папку…", "folderDialog(" + j + ")", "trash", "danger") +
      (groups[j][0].startsWith("Bonk!")
        ? link(remote("bonk").url, "Bonk! · Gumroad")
        : "") +
      (groups[j][0].startsWith("NardoPaws") ? pawLink() : "") +
      sources
        .map((i) =>
          btn(info(i).title || pretty(i), "details(" + i + ")", "box"),
        )
        .join("") +
      "</div>" +
      arr.map((x) => file(x.i)).join("");
  };
  return actions + (html || empty());
}

function showShader() {
  const current = P[pid].shader?.name;
  const g = products.find(
    (x) =>
      x.name ===
      (current === "com.poiyomi.pro" ? "Poiyomi Pro" : "Poiyomi Toon"),
  );
  if (g) variants(g.index);
  else toast("Нет локальных версий");
}
function relatedKits(i) {
  let r = info(i);
  if (r.author !== "DrowsyFirefox") return "";
  let dir = A[i][0].slice(0, A[i][0].lastIndexOf("\\") + 1);
  let ids = [...pathIndex.values()].filter(
    (j) => A[j][0].startsWith(dir) && j !== i && info(j).author === r.author,
  );
  if (!ids.length) return "";
  return (
    "<details><summary>Комплект · DrowsyFirefox · " +
    (ids.length + 1) +
    ' пакетов</summary><div class="tools">' +
    ids.map((j) => btn(pretty(j), "details(" + j + ")", "box")).join("") +
    "</div></details>"
  );
}
