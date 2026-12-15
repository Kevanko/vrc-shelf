function galleryKey(i) {
  return "photos:" + (info(i).customKey || A[i][0]);
}
function album(i) {
  return JSON.parse(localStorage[galleryKey(i)] || '{"own":[],"hidden":[]}');
}
function saveAlbum(i, data) {
  try {
    localStorage[galleryKey(i)] = JSON.stringify(data);
    details(i);
    render(true);
  } catch {
    toast("Не хватает места для фото. Удали лишние пользовательские превью.");
  }
}
async function addPhotos(i, files) {
  let data = album(i);
  for (const f of files) {
    if (!/^image\/(jpeg|png|webp|gif)$/.test(f.type)) continue;
    const bitmap = await createImageBitmap(f),
      canvas = document.createElement("canvas"),
      ratio = Math.min(1, 1100 / Math.max(bitmap.width, bitmap.height));
    canvas.width = bitmap.width * ratio;
    canvas.height = bitmap.height * ratio;
    canvas
      .getContext("2d")
      .drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    bitmap.close();
    const photo = canvas.toDataURL("image/jpeg", 0.84);
    if (!data.own.includes(photo)) data.own.unshift(photo);
  }
  saveAlbum(i, data);
}
function photoPicker(i) {
  const input = document.createElement("input");
  input.type = "file";
  input.multiple = true;
  input.accept = "image/png,image/jpeg,image/webp,image/gif";
  input.onchange = () => addPhotos(i, input.files);
  input.click();
}
function removePhoto(i) {
  let data = album(i),
    pic = m.querySelector(".frame img")?.getAttribute("src");
  if (!pic) return;
  if (data.own.includes(pic)) data.own = data.own.filter((x) => x !== pic);
  else if (localStorage["cover:" + A[i][0]] === pic)
    localStorage.removeItem("cover:" + A[i][0]);
  else data.hidden.push(pic);
  saveAlbum(i, data);
}
function zoomPhoto(i) {
  const url = m.querySelector(".frame img").src;
  dialog(
    "Превью",
    btn("К ассету", "details(" + i + ")", "back") +
      `<img class="zoomPhoto" src="${esc(url)}">`,
  );
}
function photoSlot(i) {
  return `<button class="photoSlot" data-id="${i}" aria-label="Добавить фото" title="Добавить фото или перетащить сюда" onclick="photoPicker(${i})" ondragover="event.preventDefault()" ondrop="event.preventDefault();addPhotos(${i},event.dataTransfer.files)">${icon("plus", 21)}</button>`;
}
function editTitle(i) {
  let r = info(i),
    field = document.createElement("input");
  field.value = r.title || pretty(i);
  field.maxLength = 120;
  const h = m.querySelector("h2");
  h.replaceChildren(field);
  field.focus();
  field.select();
  field.onkeydown = (e) => {
    if (e.key === "Enter") field.blur();
    if (e.key === "Escape") {
      e.preventDefault();
      field.value = "";
      field.blur();
    }
  };
  field.onblur = () => {
    if (!m.open || !field.isConnected) return;
    const title = field.value.trim();
    if (title) {
      const key = r.sha || r.customKey;
      corrections[key] = { ...corrections[key], title };
      localStorage.corrections = JSON.stringify(corrections);
      buildProducts();
      render(true);
    }
    details(i);
  };
}
function noteSave(i, input) {
  notes[A[i][0]] = input.value.trim();
  localStorage.notes = JSON.stringify(notes);
  render(true);
}
function tagSave(i, input) {
  let sha = info(i).sha || info(i).customKey;
  if (!sha) return;
  corrections[sha] = {
    ...corrections[sha],
    tags: uniq(
      input.value
        .split(",")
        .map((x) => x.trim())
        .filter(Boolean),
    ),
  };
  localStorage.corrections = JSON.stringify(corrections);
  buildProducts();
  render(true);
}

async function loadPackages() {
  repo = await api("listing");
  if (mode === "project" && tab === 2) render(true);
}
let refreshingVcc = false;
async function refreshCatalog() {
  if (refreshingVcc || busy) return;
  refreshingVcc = true;
  const active = () => mode === "project" && tab === 2;
  if (active()) render(true);
  try {
    await loadPackages();
    await api("repos");
    await loadPackages();
    toast("Список пакетов обновлён");
  } finally {
    refreshingVcc = false;
    if (active()) render(true);
  }
}
function packageToolbar(sets, i) {
  return `<div class="pkgHeader"><div class="row">${["Установлены", "Обновления", "Доступны", "Рекомендуем", "Все", "Unity"].map((x, j) => ((j === 3 || j === 5) && !sets[j].length ? "" : btn(x + " · " + sets[j].length, "pkgTab=" + j + ";page=0;render()", "", pkgTab === j ? "on" : ""))).join("")}</div>${pkgTab === 5 ? "" : btn("Добавить пакет", "addPackage()", "plus", "primary")}</div>
 <div class="tools pkgTools" ${pkgTab === 5 ? 'style="display:none"' : ""}>${selector(
   uniq(
     Object.values(repo)
       .map((x) => x.repo)
       .filter(Boolean),
   ).sort(),
   pkgSource,
   "pkgSource",
   "Все источники",
 )}<label class="shelfSwitch"><input type="checkbox" ${beta ? "checked" : ""} onchange="setBeta(this.checked)">Бета-версии</label><span class="space"></span>${btn("Проверить обновления", "refreshCatalog()", "sync", refreshingVcc ? "spin" : "", true)}${btn("Установить недостающие пакеты", "vpmAction(" + i + ",'resolve','')", "layers")}</div>`;
}
function addPackage() {
  dialog(
    "Добавить пакет",
    `<div class="addWays">${btn("Из каталога VCC", "m.close();pkgTab=2;pkgSource='';q.value='';page=0;loadPackages()", "box")}${btn("Подключить источник по ссылке", "addRepo()", "open")}${btn("Папка VPM с package.json", "pickPackage()", "folder")}${btn("Файл .unitypackage", "importPackage()", "plus")}</div><p>Пакеты VPM появятся в каталоге VCC. Файлы Unity добавляются через библиотеку ассетов.</p>`,
  );
}
async function pickPackage() {
  const data = await work("pick", {}, "new");
  if (!data.name) return;
  dialog(
    "Подключить локальный пакет?",
    `<h3>${esc(data.name)} · ${esc(data.version)}</h3><p>${esc(data.path)}</p><p>Эта папка станет источником в VCC. Установка в проект выполняется отдельно.</p><button class="primary" id="registerPkg">Добавить в VCC</button>`,
  );
  $("registerPkg").onclick = async (e) => {
    e.target.disabled = true;
    await work("register", data, "new");
    m.close();
    pkgTab = 4;
    pkgSource = "";
    q.value = data.name;
    await loadPackages();
  };
}
async function importPackage() {
  const result = await api("inbox/files");
  if (!result.length) return;
  const path = result
    .find(
      (x) =>
        x.startsWith("Добавлено · ") &&
        x.split(" · ")[1]?.toLowerCase().endsWith(".unitypackage"),
    )
    ?.split(" · ")[1];
  m.close();
  await scan();
  const id = Object.keys(A).find(
    (k) => path && A[k][0].endsWith("\\Assets\\" + path),
  );
  if (id != null) choose(+id);
  else toast(result.join(" · "));
}
function versionTag(n) {
  return Math.floor(n / 100) + "." + String(n % 100).padStart(2, "0");
}
function projectVersion(p, t) {
  const row = versionsByProject[p.path]?.find((r) => r[0] === t);
  return row?.[3] ? versionTag(row[3]) : date(t);
}
function readableChanges(rows) {
  if (!rows.length)
    return "<p>С последнего сохранения файлы не изменились.</p>";
  const counts = new Map();
  for (let [n, k] of rows) {
    const group = /\.temp\//i.test(n)
      ? "Служебные файлы пакетов"
      : /\.unity$/i.test(n)
        ? "Сцены"
        : /\.prefab$/i.test(n)
          ? "Префабы"
          : diffGroup(n, "asset");
    const data = counts.get(group) || { add: 0, change: 0, drop: 0, names: [] };
    data[k]++;
    data.names.push(n);
    counts.set(group, data);
  }
  return `<div class="readable">${[...counts]
    .sort(
      ([a], [b]) =>
        Number(["Сцены", "Префабы"].includes(b)) -
        Number(["Сцены", "Префабы"].includes(a)),
    )
    .map(
      ([k, c]) =>
        `<details><summary>${esc(k)} <small>${[c.change && "Изменено " + c.change, c.add && "Добавлено " + c.add, c.drop && "Убрано " + c.drop].filter(Boolean).join(" · ")}</small></summary><div class="checks">${c.names.map((n) => `<p>${esc(n)}</p>`).join("")}</div></details>`,
    )
    .join("")}</div>`;
}
async function historySummary(i, h) {
  const box = $("sinceBackup"),
    versions = h.filter((r) => r[2] !== "7z");
  if (!box) return;
  if (!versions.length) {
    box.innerHTML = "<p>Сохрани первую версию для отслеживания изменений.</p>";
    return;
  }
  const p = P[i],
    s = { i, when: D.when, path: p.path, b: 0 };
  box.innerHTML = `<div class="row"><h3 class="space">Изменения в проекте</h3><select id="sinceVersion">${versions.map(([t, , , n]) => `<option value="${t}">С версии ${versionTag(n)} · ${date(t)}</option>`).join("")}</select></div><div id="sinceContent"></div>`;
  const select = $("sinceVersion"),
    target = $("sinceContent");
  select.onchange = async () => {
    s.a = +select.value;
    select.disabled = true;
    target.textContent = "Сверяю сохранённые файлы…";
    try {
      while (busy && target.isConnected)
        await new Promise((r) => setTimeout(r, 350));
      if (!target.isConnected) return;
      const rows = await diffRequest(s, "list");
      target.innerHTML =
        readableChanges(rows) +
        (rows.length
          ? btn(
              "Посмотреть и вернуть файлы",
              "diffOpen(" + i + "," + s.a + ",true)",
              "history",
              "add",
            )
          : "");
    } catch (e) {
      target.textContent = e.message;
    } finally {
      select.disabled = false;
    }
  };
  select.onchange();
}
async function restoreReview(i, t) {
  const p = P[i],
    s = { i, when: D.when, path: p.path, a: t, b: 0 };
  dialog(
    "Вернуть проект к версии " + projectVersion(p, t),
    '<div id="restoreSummary">Проверяю изменения…</div>',
  );
  const box = $("restoreSummary");
  try {
    const rows = await diffRequest(s, "list", { full: true });
    if (!box.isConnected) return;
    if (!rows.length) {
      box.textContent = "Проект уже совпадает с этой версией.";
      return;
    }
    const reverse = rows.map(([n, k]) => [
      n,
      k === "add" ? "drop" : k === "drop" ? "add" : k,
    ]);
    box.innerHTML = `<p>После восстановления · ${esc(p.name)}</p>${readableChanges(reverse)}<p>Текущая версия сохранится автоматически. Несохранённые в редакторе изменения не входят в бекап.</p><div class="tools">${btn("Выбрать файлы", "diffOpen(" + i + "," + t + ",true)", "file")}${reverse.some(([n, k]) => k === "drop" && /\.temp\//i.test(n)) ? "В старом архиве нет части файлов пакетов .temp. Выбери точечное восстановление." : btn("Восстановить проект", "switchVersion(" + i + "," + t + ")", "history", "primary")}</div>`;
  } catch (e) {
    box.textContent = e.message;
  }
}

Object.assign(paths, {
  gear: "M10 3h4l.6 2.4 2 .9 2.2-1.1 2 3.5-2 1.7v3.2l2 1.7-2 3.5-2.2-1.1-2 .9L14 21h-4l-.6-2.4-2-.9-2.2 1.1-2-3.5 2-1.7v-3.2l-2-1.7 2-3.5 2.2 1.1 2-.9zM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
  music:
    "M9 17V6L21 3V15M9 9l12-3M9 17a3.5 2.5 0 1 1-7 0 3.5 2.5 0 1 1 7 0M21 15a3.5 2.5 0 1 1-7 0 3.5 2.5 0 1 1 7 0",
  unity:
    "M12 2l8.7 5v10L12 22l-8.7-5V7zM12 2v5M3.3 7l8.7 5 8.7-5M12 12v10M3.3 17l4.3-2.5m8.8 0 4.3 2.5",
  animation:
    "M3 5h18v14H3zM7 5v14M17 5v14M3 10h4M3 14h4M17 10h4M17 14h4M11 10l3 2-3 2z",
  code: "M7 7l-5 5 5 5M17 7l5 5-5 5M14 4l-4 16",
  up: "M12 20V5M6 11l6-6 6 6",

  play: "M7 4L20 12 7 20Z",
  pencil: "M4 20l5-1L21 7l-4-4L5 15zM14 6l4 4",
  history: "M3 11a9 9 0 1 1 2 7M3 4v7h7M12 7v5l4 2",
  file: "M6 3h8l5 5v13H6zM14 3v6h5",
  down: "M12 4v15M5 12l7 7 7-7",
});
async function work(op, data = {}, i = pid) {
  const result = await (
    await fetch("/work/" + i, {
      method: "POST",
      headers: {
        "X-Shelf": String(D.when),
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ op, ...data }),
    })
  ).json();
  if (result?.error) throw Error(result.error);
  return result;
}
function projectHead(i) {
  const p = P[i],
    img = coverUrl(i);
  return `<div class="projectHead">${btn("Назад", "goBack()", "back", "", true)}<button class="projectPic" title="Сменить обложку" onclick="customPath=P[pid].path;$('cover').click()">${img ? `<img src="${esc(img)}">` : icon("user", 28)}</button><div class="space cut"><h2 class="cut" title="${esc(p.path)}">${esc(p.name)}</h2><p class="cut">${esc([projectBase(p), p.baseVersion, p.version && "Unity " + p.version, size(p.bytes), num(p.files || 0) + " файлов"].filter(Boolean).join("  ·  "))}</p>${projectStatus(p)}</div>${btn("Папка проекта", "api('folder/" + i + "')", "folder", "", true)}${btn("Избранный проект", "favorite(" + i + ")", "star", favorites.includes(p.path) ? "fav" : "", true)}${p.open ? "" : btn("Запустить Unity", "launchEditor(" + i + ")", "play", "primary launch", true)}</div>`;
}
async function newProject() {
  const { list, categories } = await work("templates", {}, "new");
  const gen = D.when;
  const rows = list.concat(
    P.map((p, i) => ({ ...p, source: i })).filter((p) => p.assets && !p.world),
  );
  dialog(
    "Создать проект",
    `<div class="newProject"><label>Название<input id="newName" placeholder="Например, Nova · Winter" maxlength="90"></label><label>Модель · автоматически или вручную<input id="newCategory" list="categoryNames" placeholder="Определить автоматически" maxlength="90"><datalist id="categoryNames">${categories.map((c) => `<option value="${esc(c)}">`).join("")}</datalist></label><div class="tools">${categories
      .slice(0, 7)
      .map((c, j) =>
        btn(
          c,
          "$('newCategory').value=$('categoryNames').options[" +
            j +
            "].value;$('newCategory').dispatchEvent(new Event('input'))",
        ),
      )
      .join("")}</div><label>Unity<select id="newVersion">${uniq(
      rows.map((r) => r.version),
    )
      .filter(Boolean)
      .map((ver) => `<option>${esc(ver)}</option>`)
      .join(
        "",
      )}</select></label><label>Шаблон VCC или проект с готовым аватаром<select id="newTemplate"></select></label><p id="newExplain"></p><p id="newLocation"></p><button class="primary" id="newSubmit">Создать проект</button></div>`,
  );
  const preview = () => {
    const r = rows[+$("newTemplate").value];
    if (!r) return;
    $("newExplain").textContent =
      r.source != null
        ? "Скопируются Assets, Packages и ProjectSettings. Перед публикацией проверь ID аватара."
        : (r.installed
            ? ""
            : "Редактор этой версии не найден в стандартной папке. ") +
          "После создания установи зависимости во вкладке «Пакеты».";
    $("newLocation").textContent =
      shelfDir +
      "\\Projects\\01 - Аватары\\" +
      ($("newCategory").value.trim() || projectBase(r) || "Без категории") +
      "\\" +
      $("newName").value;
  };
  $("newVersion").onchange = () => {
    $("newTemplate").innerHTML = rows
      .map((r, j) =>
        r.version === $("newVersion").value
          ? `<option value="${j}">${r.source != null ? "Проект" : "VCC"} · ${esc(r.name)}${r.source != null ? " · " + size(r.bytes) : ""}</option>`
          : "",
      )
      .join("");
    preview();
  };
  $("newTemplate").onchange =
    $("newName").oninput =
    $("newCategory").oninput =
      preview;
  $("newVersion").onchange();
  $("newSubmit").onclick = async (e) => {
    if (gen !== D.when || busy)
      return toast("Дождись обновления каталога и открой форму заново");
    const r = rows[+$("newTemplate").value],
      b = e.target;
    b.disabled = true;
    b.textContent = "Создаю…";
    try {
      let item = await work(
        "create",
        {
          name: $("newName").value.trim(),
          category:
            $("newCategory").value.trim() || projectBase(r) || "Без категории",
          template: r.path,
          version: r.version,
        },
        r.source ?? "new",
      );
      if (b.isConnected) m.close();
      await scan();
      const i = P.findIndex((x) => lower(x.path) === lower(item.path));
      if (i >= 0) openProject(i);
      else toast("Проект создан · " + item.path);
    } catch (err) {
      toast(err.message);
    } finally {
      b.disabled = false;
      b.textContent = "Создать проект";
    }
  };
}
let disk = null;
function extOf(n) {
  return (
    n
      .split("/")
      .pop()
      .match(/\.[^./]+$/)?.[0]
      .toLowerCase() || "без расширения"
  );
}
function fileGlyph(n) {
  const ext = extOf(n).slice(1);
  return /^(mp3|wav|flac|ogg|m4a|aif|aiff)$/.test(ext)
    ? "music"
    : /^(unitypackage|unity)$/.test(ext)
      ? "unity"
      : /^(fbx|obj|prefab|glb|gltf)$/.test(ext)
        ? "box"
        : /^(png|jpg|tga|jpeg|webp|exr|gif|bmp)$/.test(ext)
          ? "image"
          : /^(anim|controller|mp4|mov|webm)$/.test(ext)
            ? "animation"
            : /^(cs|shader|json|hlsl|xml)$/.test(ext)
              ? "code"
              : /^(mat|asset|shadergraph)$/.test(ext)
                ? "layers"
                : /^(rar|zip|7z)$/.test(ext)
                  ? "save"
                  : "file";
}
function fileBadge(n) {
  const ext = extOf(n),
    names = {
      ".spp": ["Pt", "#9aff55", "Substance 3D Painter"],
      ".psd": ["Ps", "#52c6ff", "Photoshop"],
      ".blend": ["Bl", "#ff9949", "Blender"],
      ".unitypackage": ["UP", "#c6afff", "Архив Unity"],
      ".unity": ["Sc", "#77e4c4", "Сцена"],
      ".prefab": ["◆", "#71bdff", "Префаб"],
    },
    [title, color, hint] = names[ext] || [
      ext.slice(1, 5).toUpperCase(),
      "#b8c5db",
      ext,
    ];
  const glyph = fileGlyph(n);
  return `<span class="fileBadge" style="color:${{ music: "#e9a1ce", box: "#80c6ff", image: "#77dfc8", animation: "#f1bf83", unity: "#dedaff" }[glyph] || color}" title="${esc(hint)}">${[".psd", ".spp", ".blend"].includes(ext) ? esc(title) : icon(glyph, 21)}</span>`;
}
function diskUI(i) {
  const key = P[i].path + D.when;
  if (disk?.key !== key) {
    const state = (disk = {
      key,
      i,
      dir: "",
      ext: "",
      order: localStorage.diskOrder || "size",
      kind: "all",
      rows: null,
    });
    work("files", {}, i)
      .then((rows) => {
        state.rows = rows;
        state.exts = [...new Set(rows.map((r) => extOf(r[0])))].sort();
        if (disk === state && $("diskArea"))
          $("diskArea").innerHTML = diskTable(state);
      })
      .catch((e) => {
        if (disk === state && $("diskArea"))
          $("diskArea").textContent = e.message;
      });
  }
  return `<div id="diskArea">${disk.rows ? diskTable(disk) : "Читаю файлы проекта…"}</div>`;
}
function diskChange(k, val) {
  disk[k] = val;
  if (k === "kind" && val !== "folders") disk.dir = "";
  page = 0;
  render(true);
}
async function diskDups() {
  const state = disk;
  state.dir = "";
  state.ext = "";
  q.value = "";
  if (!state.groups) {
    $("diskStatus").textContent =
      "Проверяю содержимое файлов с одинаковым размером…";
    try {
      state.groups = await work("duplicates", {}, state.i);
      state.same = new Map(
        state.groups.flatMap((x, k) => x.files.map((n) => [n, k])),
      );
    } catch (e) {
      return toast(e.message);
    }
  }
  if (disk === state && $("diskArea")) diskChange("kind", "dups");
}
function diskTable(s) {
  let prefix = s.dir ? s.dir + "/" : "",
    dirDates = new Map(),
    dirs = new Map(),
    rows = [];
  for (let [j, [name, n, t]] of s.rows.entries()) {
    if (
      !name.startsWith(prefix) ||
      !match(name) ||
      (s.ext && extOf(name) !== s.ext)
    )
      continue;
    if (s.kind === "dups" && !s.same?.has(name)) continue;
    if (
      s.kind === "tips" &&
      !/\.(unitypackage|zip|7z|rar|bak|spp|blend|psd)$|(_Backups|autosave)/i.test(
        name,
      )
    )
      continue;
    const tail = name.slice(prefix.length);
    if (s.kind === "folders" && tail.includes("/")) {
      let dir = tail.split("/")[0];
      dirDates.set(dir, Math.max(dirDates.get(dir) || 0, t));
      dirs.set(dir, (dirs.get(dir) || 0) + n);
    } else rows.push({ name, n, t, j });
  }
  const factor = direction("disk");
  const compare = (a, b) =>
    factor *
    (s.order === "size"
      ? b.n - a.n
      : s.order === "date"
        ? b.t - a.t
        : coll.compare(a.name, b.name));
  rows.sort(compare);
  if (s.kind === "dups") {
    const rank = new Map();
    for (const r of rows) {
      const key = s.same.get(r.name);
      if (!rank.has(key)) rank.set(key, rank.size);
    }
    rows.sort(
      (a, b) => rank.get(s.same.get(a.name)) - rank.get(s.same.get(b.name)),
    );
  }
  s.dirs = [...dirs.keys()].sort(
    (a, b) =>
      factor *
      (s.order === "name"
        ? coll.compare(a, b)
        : s.order === "date"
          ? dirDates.get(b) - dirDates.get(a)
          : dirs.get(b) - dirs.get(a)),
  );
  rows.unshift(
    ...s.dirs.map((d, k) => ({ name: d, n: dirs.get(d), folder: k })),
  );
  const count = rows.length;
  page = Math.max(0, Math.min(page, Math.ceil(count / 32) - 1));
  const all = rows.reduce((n, x) => n + x.n, 0);
  return `<div class="tools diskNav">${[
    ["all", "Файлы", "file"],
    ["folders", "Папки", "folder"],
    ["dups", "Дубли", "layers"],
    ["tips", "Рекомендации", "star"],
  ]
    .map(([k, t, g]) =>
      btn(
        t,
        k === "dups" ? "diskDups()" : "diskChange('kind','" + k + "')",
        g,
        s.kind === k ? "on" : "",
      ),
    )
    .join(
      "",
    )}<span class="space"></span><select onchange="diskChange('ext',this.value)"><option value="">Все форматы</option>${s.exts.map((x) => `<option ${s.ext === x ? "selected" : ""}>${esc(x)}</option>`).join("")}</select></div><div class="resultTools">${order("disk", s.order)}${pager(count, 32)}</div>
 <div class="row crumbs">${s.dir ? btn("На уровень выше", "diskChange('dir',disk.dir.split('/').slice(0,-1).join('/'))", "back", "", true) : ""}${btn("Проект", "diskChange('dir','')", "disk")}${
   s.dir
     ? s.dir
         .split("/")
         .map(
           (x, k) =>
             " / " +
             btn(
               x,
               "diskChange('dir',disk.dir.split('/').slice(0," +
                 (k + 1) +
                 ").join('/'))",
             ),
         )
         .join("")
     : ""
 }<span class="space"></span><small id="diskStatus" title="Без .meta, временных файлов и кэша">${num(count)} без .meta · ${size(all)}</small></div>
 ${s.kind === "dups" ? `<p>Совпадают байт в байт по SHA-256. Лишний объём в Assets · ${size(s.groups.reduce((n, g) => n + (g.files.length - 1) * g.size, 0))}. Проверь ссылки перед удалением.</p>` : s.kind === "tips" ? "<p>Архивы, автосохранения и исходники стоит проверить для переноса. Они могут понадобиться для редактирования.</p>" : ""}
 ${
   rows
     .slice(page * 32, page * 32 + 32)
     .map(({ name, n, t, j, folder }) =>
       folder != null
         ? `<div class="diskLine"><button class="diskTitle" onclick="diskChange('dir',(disk.dir?disk.dir+'/':'')+disk.dirs[${folder}])">${icon("folder", 23)}<b class="space cut">${esc(name)}</b>${size(n)}</button>${(s.dir + "/" + name).startsWith("Assets/") ? btn("Удалить папку", "removeEntry(" + folder + ",true)", "trash", "danger", true) : ""}</div>`
         : `<div class="diskLine"><button class="diskTitle" onclick="diskInfo(${j})">${fileBadge(name)}<span class="space cut"><b>${esc(name.split("/").pop())}</b><small class="cut">${esc(name.includes("/") ? name.slice(0, name.lastIndexOf("/")) : "Корень проекта")}${s.kind === "dups" ? " · группа " + (s.same.get(name) + 1) : ""}</small></span></button><small>${size(n)}</small>${btn("Показать в папке", "diskShow(" + j + ")", "folder", "", true)}${name.startsWith("Assets/") ? btn("Удалить файл", "removeEntry(" + j + ")", "trash", "danger", true) : ""}</div>`,
     )
     .join("") || "<p>Здесь нет подходящих файлов.</p>"
 }${pager(count, 32)}`;
}
function diskShow(j) {
  return work("show", { name: disk.rows[j][0] }, disk.i);
}
async function diskInfo(j) {
  const state = disk,
    [name, n, t] = state.rows[j],
    local = name.startsWith("Assets/"),
    path = P[state.i].path + "\\" + name.replaceAll("/", "\\");
  dialog(
    name.split("/").pop(),
    `<div class="diskPreview"><div id="diskImage">${fileBadge(name)}</div><div><b>${size(n)} · ${date(t)}</b><p>${esc(name)}</p>${name.endsWith(".unitypackage") ? "<p>Архив лежит в папке проекта. Его содержимое может быть не импортировано.</p>" : ""}<div class="tools">${btn("Показать в папке", "diskShow(" + j + ")", "folder")}${local ? btn("Связи и удаление", "diskLinks(" + j + ")", "layers", "primary") : ""}</div></div></div><div id="diskLinks"></div>`,
  );
  let box = $("diskImage");
  if (
    !/\.(png|jpe?g|gif|webp|bmp|tga|fbx|unitypackage|prefab|unity)$/i.test(name)
  )
    return;
  if (!state.pictures) {
    const items = Array.isArray(A) ? A : await api("items");
    if (state !== disk) return;
    const prefix = P[state.i].path + "\\";
    state.pictures = new Map();
    items.forEach((row, id) => {
      if (row[0].startsWith(prefix)) state.pictures.set(row[0], [id, row]);
    });
  }
  if (!box.isConnected || state !== disk) return;
  const entry = state.pictures.get(path);
  if (!entry) return;
  const [index, item] = entry;
  A[index] = item;
  let picture = assetImg(index);
  if (picture) box.innerHTML = `<img src="${esc(picture)}">`;
  if (/\.(fbx|unitypackage)$/i.test(name))
    box.innerHTML += btn("3D-превью", "viewer(" + index + ")", "box");
}
async function diskLinks(j) {
  const state = disk,
    [name] = state.rows[j],
    box = $("diskLinks");
  box.textContent = "Ищу ссылки в сценах, префабах и материалах…";
  try {
    const r = await work("links", { name }, state.i);
    if (!box.isConnected) return;
    box.innerHTML = `<h3>Используют этот файл · ${r.incoming.length}</h3><div class="checks">${r.incoming.map((x) => `<p>${esc(x.path)} · строка ${x.line}</p>`).join("") || "Прямых текстовых ссылок нет. Возможны ссылки из кода и двоичных файлов."}</div><details><summary>Зависимости · ${r.outgoing.length}</summary><div class="checks">${r.outgoing.map((x) => esc(x)).join("<br>")}</div></details><div class="tools">${!r.meta ? "Нет .meta · удаление недоступно" : r.incoming.length ? "Удаление заблокировано" : btn("Удалить из проекта", "removeOne(" + j + ")", "trash", "danger")}</div>`;
  } catch (e) {
    box.textContent = e.message;
  }
}
function removeOne(j) {
  return removeEntry(j);
}
async function removeEntry(j, folder = false) {
  const state = disk,
    name = folder ? state.dir + "/" + state.dirs[j] : state.rows[j][0],
    op = folder ? "folder" : "single",
    gen = D.when;
  dialog(
    folder ? "Удалить папку?" : "Удалить файл?",
    `<p>${esc(name)}</p><div id="entryPlan">Проверяю сцены и связи с другими файлами…</div>`,
  );
  const box = $("entryPlan");
  try {
    const plan = await work(op, { name }, state.i);
    if (!box.isConnected || !m.open) return;
    const used = plan.rows.filter((x) => x.refs?.length);
    box.innerHTML = `<h3>Объектов · ${plan.rows.length}　${size(plan.rows.reduce((a, x) => a + x.size, 0))}</h3>${plan.blocked ? `<p>Удаление заблокировано. Сначала убери эти ссылки.</p><div class="checks">${used.map((x) => `<b>${esc(x.path)}</b>${x.refs.map((y) => `<p>↳ ${esc(y.path)} · строка ${y.line || "—"}</p>`).join("")}`).join("")}</div>` : `<p>Внешних текстовых ссылок не найдено. Код и двоичные файлы могут использовать эти данные. Откат — в истории действий.</p><details><summary>Что будет удалено</summary><div class="checks">${plan.rows.map((x) => esc(x.path)).join("<br>")}</div></details><div class="tools"><button id="deleteOne" class="danger">Удалить из проекта</button>${btn("Отмена", "m.close()")}</div>`}`;
    if (plan.blocked) return;
    $("deleteOne").onclick = async (ev) => {
      if (state !== disk || gen !== D.when)
        return toast("Проект изменился. Открой проверку заново.");
      ev.currentTarget.disabled = true;
      await work(op, { name, token: plan.token }, state.i);
      m.close();
      disk = null;
      await scan();
      toast("Удалено · откат в истории");
    };
  } catch (e) {
    box.textContent = e.message;
  }
}
