let X = { public: {}, catalog: {}, matches: {} },
  repo = {},
  starred = JSON.parse(localStorage.starred || "[]"),
  baseFilter = "",
  catFilter = "",
  assetSort = localStorage.assetSort || "date",
  onlyFav = false,
  onlyNew = false,
  layout = "grid",
  syncing = false,
  available = false;
const kinds = [
  "Все типы",
  "Пакет",
  "Префаб",
  "Модель",
  "Текстура",
  "Материал",
  "Сцена",
  "Архив",
  "Исходник",
  "Шейдер",
  "Звук",
  "Анимация",
  "Unity Asset",
];
const cats = [
  "",
  "Аватары",
  "Одежда",
  "Волосы",
  "Аксессуары",
  "Шейдеры",
  "Эффекты",
  "Трекинг",
  "Инструменты",
  "Системы",
  "Текстуры",
  "Разное",
];
function info(i) {
  const recordInfo = record(A[i][0]);
  if (recordInfo?.store) return recordInfo;
  const g = products?.find((g) => g.projectOnly && g.ids.includes(+i));
  if (!g) {
    if (A[i][1] === "Префаб") {
      const sources = prefabSources(i),
        exact = sources.filter(
          (x) => x.source.sha && x.source.sha === P[A[i][3]]?.hashes?.[i],
        );
      const stores = uniq(
        (exact.length ? exact : sources).map((x) => record(x.path)?.store),
      );
      if (stores.length === 1) return { ...recordInfo, store: stores[0] };
    }
    return recordInfo || {};
  }
  return {
    title: g.name,
    tags: g.tags,
    customKey: "embedded:" + g.store,
    author: g.maker,
    store: g.store,
    bases: g.bases,
    prefabs: g.ids.length,
    category: String(cats.indexOf(g.cat)).padStart(2, "0"),
  };
}
function category(r) {
  return cats[parseInt(r.category)] || "";
}
function remote(k) {
  return X.public[k] || {};
}
function preview(k) {
  return k ? "/media/" + k : "";
}
function projectBase(p) {
  if (
    p.world ||
    p.path.includes("\\Worlds\\") ||
    p.path.includes("\\02 - Миры\\")
  )
    return "";
  if (p.dragon) return "Nardoragon";
  let s = lower(p.path + " " + (p.baseDirs || []).join(" "));
  return /rexouium|disko rex/.test(s)
    ? "Rexouium"
    : /nardoragon/.test(s)
      ? "Nardoragon"
      : /novabeast/.test(s)
        ? "Novabeast"
        : /nebula/.test(s)
          ? "Nebula"
          : /delphy/.test(s)
            ? "Delphy"
            : p.path.match(/\\Projects\\01 - Аватары\\([^\\]+)\\/i)?.[1] || "";
}
function link(url, t = "Страница") {
  if (!url || !/^https:\/\/[a-zA-Z0-9._/-]+$/.test(url)) return "";
  return (
    '<button title="' +
    esc(url) +
    '" onclick="event.stopPropagation();api(\'link/' +
    esc(url.slice(8)) +
    "')\">" +
    esc(t) +
    icon("open", 15) +
    "</button>"
  );
}
function baseLink(p) {
  let b = projectBase(p),
    store = remote(lower(b));
  return b
    ? link(store.url, b + (store.version ? " · " + store.version : ""))
    : "";
}
function imageUrl(i, j) {
  let a = P[i].avatars[j];
  return a
    ? preview(remote(a.id).pic) || (a.pic ? "/avatar/" + i + "/" + j : "")
    : "";
}
function coverUrl(i) {
  let p = P[i];
  if (localStorage["cover:" + p.path]) return localStorage["cover:" + p.path];
  if (p.world || p.path.includes("\\Worlds\\"))
    return preview(remote(p.world?.id).pic);
  let best = p.avatars
    .map((a, j) => [
      visibleAvatar(a) ? imageUrl(i, j) : "",
      20 * Number(j === 0 && !!a.updated) +
        10 * !!a.pic +
        5 * !!a.localName +
        Number(
          a.scenes.some((s) =>
            lower(s)
              .replace(/[^a-z0-9]/g, "")
              .includes(
                lower(p.name)
                  .replace(/[^a-z0-9]/g, "")
                  .slice(0, 5),
              ),
          ),
        ) *
          3 +
        Number(lower(a.name || "").includes(lower(p.name).split(" ")[0])) * 7,
    ])
    .filter((x) => x[0])
    .sort((a, b) => b[1] - a[1])[0];
  return best?.[0] || (p.cover != null ? "/pic/" + p.cover : "");
}
async function extra() {
  let x = await api("extra");
  X = {
    imports: x.imports,
    posters: x.posters || {},
    matches: x.matches || {},
    public: x.public || {},
    catalog: x.catalog || {},
    prefabs: x.prefabs || {},
  };
  applyStores();
  mapPrefabs();
  buildProducts();
  for (let [from, to] of Object.entries(x.redirects || {})) {
    if (notes[from] && !notes[to]) notes[to] = notes[from];
    if (starred.includes(from) && !starred.includes(to)) starred.push(to);
  }
  for (let p of P) {
    for (let a of p.avatars) {
      let r = remote(a.id);
      a.localName ??= a.name || "";
      a.name = r.name || a.localName;
      a.desc = a.desc || r.desc;
    }
    p.knownWorld = remote(p.world?.id).name;
  }
}
let mediaPending = false,
  indexingLibrary = false,
  readingMetadata = false;
async function syncMedia() {
  if (syncing) {
    mediaPending = true;
    return;
  }
  syncing = true;
  try {
    indexingLibrary = readingMetadata = true;
    const redraw = () => {
      if (!busy && (mode !== "project" || tab === 5)) render(true);
    };
    if (products.some((g) => g.pending)) queueMicrotask(redraw);
    try {
      await api("library");
    } finally {
      readingMetadata = false;
      try {
        await extra();
      } finally {
        redraw();
      }
    }
    const first = await api("inbox/welcome");
    if (first) {
      localStorage.layoutSeen = "yes";
      if (first === "preview") await previewDrive(false);
      else toast("Библиотека готова. Оригиналы на месте.");
    }
    const external = await api("inbox/external").catch((e) => {
      toast(e.message);
      return null;
    });
    if (external?.links) toast("Создано ярлыков · " + external.links);
    indexingLibrary = false;
    if (!localStorage.layoutSeen && !m.open && !busy) await sortLibrary(true);
    if (online) {
      await api("public");
      await extra();
      redraw();
    }
    if (
      Object.entries(X.catalog).some(
        ([path, r]) =>
          path.toLowerCase().endsWith(".unitypackage") &&
          !remote(r.store).pic &&
          !(r.sha in X.posters),
      )
    ) {
      await api("posters");
      await extra();
      redraw();
    }
  } finally {
    indexingLibrary = false;
    syncing = false;
    if (mediaPending) {
      mediaPending = false;
      syncMedia().catch((e) => toast(e.message));
    }
  }
}

const autoPrefs = JSON.parse(
    localStorage.autoPrefs || '{"enabled":false,"minutes":20,"keep":8}',
  ),
  due = new Map();
function scheduleChange(key, value) {
  autoPrefs[key] = value;
  localStorage.autoPrefs = JSON.stringify(autoPrefs);
  due.clear();
  if (mode === "copies") render(true);
}
async function changeLibrary() {
  if (busy || syncing || inboxBusy)
    return toast("Дождись завершения текущей операции");
  const path = await api("inbox/choose").catch((e) => {
    toast(e.message);
    return null;
  });
  if (path) {
    toast("Открываю новую библиотеку…");
    window.ipc.postMessage("restart");
  }
}
async function sourceRows() {
  const target = $("sourceList");
  try {
    const folders = await api("inbox/sources");
    if (!target?.isConnected) return;
    target.innerHTML = folders
      .map(
        (row) =>
          '<div class="prefRow"><div class="space wrap"><b>' +
          esc(row.path) +
          "</b><p>" +
          (row.available ? "Только ярлыки" : "Диск недоступен") +
          '</p></div><button data-source="' +
          esc(row.key) +
          '" onclick="editSource(this.dataset.source)">Отключить</button></div>',
      )
      .join("");
  } catch (e) {
    if (target) target.textContent = e.message;
  }
}
async function editSource(key, mode = "attach") {
  if (busy || indexingLibrary || inboxBusy)
    return toast("Дождись обновления библиотеки");
  try {
    const result = await api("inbox/" + (key ? "detach-" + key : mode));
    if (result === false) return;
    await sourceRows();
    toast(
      key
        ? "Папка отключена. Оригиналы сохранены."
        : "Подключено. Ищу проекты и ассеты…",
    );
    await scan();
  } catch (e) {
    toast(e.message);
  }
}
function selectPreference(key) {
  for (const button of m.querySelectorAll("[data-pref]"))
    button.setAttribute("aria-pressed", String(button.dataset.pref === key));
  for (const pane of m.querySelectorAll("[data-pane]"))
    pane.hidden = pane.dataset.pane !== key;
}
function settings(section = "library") {
  const sections = [
    ["library", "folder", "Библиотека"],
    ["catalog", "box", "Каталог"],
    ["backup", "history", "Автобекапы"],
    ["app", "gear", "Приложение"],
  ];
  const toggle = (label, help, on, code) =>
    `<label class="prefRow"><div class="space"><b>${label}</b><p>${help}</p></div><span class="shelfSwitch"><input type="checkbox" ${on ? "checked" : ""} onchange="${code}"></span></label>`;
  setTimeout(() => {
    sourceRows();
    api("closeMode").then((active) => {
      if ($("trayMode")) $("trayMode").checked = active;
    });
  }, 0);
  dialog(
    "Настройки",
    `<div class="preferences settingsPanel">
 <div class="settingsNav" role="group" aria-label="Разделы настроек">
   ${sections.map(([key, glyph, name]) =>
     `<button data-pref="${key}" aria-controls="pref-${key}" onclick="selectPreference(this.dataset.pref)">${icon(glyph)}${name}</button>`
   ).join("")}
 </div>
 <div data-pane="library" id="pref-library">
 <div class="prefRow"><div class="space wrap"><b>Основная папка</b><p>${esc(D.root)}</p></div><button onclick="changeLibrary()">Сменить</button></div>
 <div class="tools"><button onclick="api('inbox/location')">${icon("folder")} Открыть папку</button><button onclick="sortLibrary()">Организовать</button></div>
 <h3>Дополнительные папки</h3>
 <p>Shelf создаст ярлыки в библиотеке. Оригиналы останутся на месте.</p>
 <div id="sourceList"></div>
 <div class="tools"><button class="primary" onclick="editSource()">${icon("plus")} Подключить папку</button>
 <button onclick="editSource(null,'discover')">${icon("search")} Найти на дисках…</button></div>
 <p>Поиск автоматически проверит все выбранные диски и найдёт проекты Unity, пакеты и ZIP-архивы с пакетами.</p>
 </div>
 <div data-pane="app" id="pref-app" hidden>
 <label class="prefRow"><div class="space"><b>Системные уведомления</b><p>Готовность библиотеки, создание ярлыков и перенос файлов.</p></div><span class="shelfSwitch"><input type="checkbox" onchange="localStorage.silentShelf=this.checked?'0':'1'" ${localStorage.silentShelf==="1"?"":"checked"}></span></label>
 <label class="prefRow"><div class="space"><b>Сворачивать в трей при закрытии</b><p>Щелчок по значку открывает Shelf. Выход — через правую кнопку.</p></div><span class="shelfSwitch"><input type="checkbox" id="trayMode" onchange="api('closeMode/'+(this.checked?'tray':'exit'))"></span></label>
 </div>
 <div data-pane="backup" id="pref-backup" hidden>
 ${toggle("Сохранять открытые проекты", "Пока запущен Shelf, сохраняются изменения на диске. Несохранённые правки в Unity в бекап не попадут.", autoPrefs.enabled, "scheduleChange('enabled',this.checked)")}
 <div class="prefRow"><label>Интервал <select onchange="scheduleChange('minutes',+this.value)">${[5, 10, 15, 20, 30, 60, 120].map((n) => `<option value="${n}" ${n === autoPrefs.minutes ? "selected" : ""}>${n} мин</option>`).join("")}</select></label><label>Хранить <select onchange="scheduleChange('keep',+this.value)">${[3, 5, 8, 10, 20, 30, 50].map((n) => `<option value="${n}" ${n === autoPrefs.keep ? "selected" : ""}>${n} версий</option>`).join("")}</select></label></div>
 <p>Старые автоматические версии удаляются после успешного сохранения. Ручные и нужные для отката базовые версии остаются. Восстановление — в истории проекта.</p>
 <small>${esc(localStorage.lastAuto || "Автоматических сохранений ещё нет")}</small>
 </div>
 <div data-pane="catalog" id="pref-catalog" hidden>
 ${toggle("Бета-версии", "Показывать предварительные выпуски пакетов.", beta, "setBeta(this.checked)")}
 ${toggle("Тестовые аватары", "Показывать примеры, черновики и аватары без имени.", localStorage.examples === "yes", "localStorage.examples=this.checked?'yes':'no';scene='';render(true)")}
 <h3>Обложки</h3>
 ${toggle("Загружать из интернета", "Запрашиваются ID VRChat, названия и страницы товаров. Файлы проектов остаются на компьютере.", online, "online=this.checked;localStorage.online=online?'yes':'no'")}
 <div class="prefRow"><div class="space"><b>VRCX · ${D.db ? "подключён" : "недоступен"}</b><p>Проверено файлов · ${num(D.seen)}　Ошибок · ${D.errors}</p></div>${btn("Найти обложки · " + coverCandidates().length, "coverSweep()", "search", "add")}</div></div></div>`,
  );
  selectPreference(section);
}
setInterval(async () => {
  if (!autoPrefs.enabled || busy || !P?.length) return;
  const now = Date.now(),
    delay = autoPrefs.minutes * 60000;
  for (const [i, p] of P.entries()) {
    if (!p.open) {
      due.delete(p.path);
      continue;
    }
    if (!due.has(p.path)) due.set(p.path, now + delay);
    if (now < due.get(p.path)) continue;
    due.set(p.path, now + delay);
    busy = true;
    try {
      const result = await api("scheduled/" + i + "/" + autoPrefs.keep);
      localStorage.lastAuto =
        p.name +
        " · " +
        new Date().toLocaleString("ru") +
        " · " +
        (result.unchanged
          ? "без изменений"
          : "сохранена версия " + versionTag(result.version));
      if (!result.unchanged) {
        await readVersions();
        mirrorBackups();
        if (mode === "project" && pid === i && tab === 4 && !m.open)
          render(true);
        toast(localStorage.lastAuto);
      }
    } catch (e) {
      localStorage.lastAuto = p.name + " · " + e.message;
      toast("Автобекап · " + e.message);
    } finally {
      busy = false;
    }
    break;
  }
}, 15000);

function jumpPage(el, n) {
  const nav = el.closest(".pageNav"),
    total = Number(nav.dataset.total),
    diff = nav.dataset.diff === "true";
  const current = diff ? diffState.page : page;
  const next = Number.isSafeInteger(n)
    ? Math.min(total, Math.max(1, n)) - 1
    : current;
  nav.querySelector("input").value = next + 1;
  if (next === current) return;
  if (diff) {
    diffState.page = next;
    diffDraw();
    return;
  }
  const y = v.scrollTop,
    top = v.querySelector(".pageNav")?.getBoundingClientRect().top;
  page = next;
  render();
  const bar = v.querySelector(".pageNav");
  if (bar && top != null)
    v.scrollTop = Math.min(
      y,
      Math.max(
        0,
        bar.getBoundingClientRect().top - v.getBoundingClientRect().top - 10,
      ),
    );
}
function pageInput(e) {
  const el = e.currentTarget,
    nav = el.closest(".pageNav"),
    here = Number(el.defaultValue);
  const steps = { ArrowUp: 1, ArrowDown: -1, PageUp: -1, PageDown: 1 };
  if (e.key === "Escape") {
    el.value = here;
    el.blur();
  } else if (e.key === "Enter" || Object.hasOwn(steps, e.key)) {
    const n =
      e.key === "Enter" ? Number(el.value) || here : here + steps[e.key];
    const root = nav.dataset.diff === "true" ? m : v;
    jumpPage(el, n);
    const box = root.querySelector(".pageNav input");
    box?.focus({ preventScroll: true });
    box?.select();
  } else return;
  e.preventDefault();
  e.stopPropagation();
}
function pager(count, limit, diff = false) {
  const total = Math.ceil(count / limit),
    current = (diff ? diffState.page : page) + 1;
  if (total < 2) return "";
  const arrow = (name, to, back, double) =>
    `<button type="button" aria-label="${name}" title="${name}" ${to < 1 || to > total || to === current ? "disabled" : ""} onclick="jumpPage(this,${to})"><svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path transform="${back ? "translate(24 0) scale(-1 1)" : ""}" d="${double ? "M6 6l6 6-6 6M13 6l6 6-6 6" : "M9 6l6 6-6 6"}"/></svg></button>`;
  return `<nav class="pageNav" aria-label="Страницы" data-total="${total}" data-diff="${diff}">${arrow("Первая страница", 1, true, true)}${arrow("Предыдущая страница", current - 1, true)}<input type="text" inputmode="numeric" autocomplete="off" aria-label="Номер страницы из ${total}" title="Номер страницы · Enter для перехода" value="${current}" onfocus="this.select()" onclick="this.select()" oninput="this.value=this.value.replace(/[^0-9]/g,'')" onkeydown="pageInput(event)" onblur="if(this.isConnected)this.value=this.defaultValue"><span>из</span><b>${total}</b>${arrow("Следующая страница", current + 1, false)}${arrow("Последняя страница", total, false, true)}</nav>`;
}
function files(list) {
  let tiles = mode === "assets" && layout === "grid",
    limit = tiles ? 24 : 40;
  page = Math.min(page, Math.max(0, Math.ceil(list.length / limit) - 1));
  return (
    '<div class="row"><p class="space">' +
    num(list.length) +
    " · " +
    size(list.reduce((t, j) => t + A[j][2], 0)) +
    "</p>" +
    pager(list.length, limit) +
    '</div><br><div class="' +
    (tiles ? "grid inventory" : "") +
    '">' +
    list
      .slice(page * limit, page * limit + limit)
      .map(tiles ? tile : file)
      .join("") +
    "</div>" +
    (!list.length ? empty() : "") +
    pager(list.length, limit)
  );
}
function toggleStar(i) {
  let path = A[i][0];
  starred = starred.includes(path)
    ? starred.filter((x) => x !== path)
    : starred.concat(path);
  localStorage.starred = JSON.stringify(starred);
  render(true);
}
function assetImg(i) {
  if (!localStorage[galleryKey(i)]) return baseAssetImg(i);
  const a = album(i),
    r = info(i),
    store = remote(r.store);
  return (
    a.own[0] ||
    [
      baseAssetImg(i),
      preview(store.pic),
      ...(store.gallery || []).map(preview),
      preview(X.posters?.[r.sha]),
      preview(r.pic),
    ].find((url) => url && !a.hidden.includes(url)) ||
    ""
  );
}
function baseAssetImg(i) {
  let [path, k, n] = A[i],
    r = info(i);
  return (
    localStorage["cover:" + path] ||
    preview(
      remote(r.store).pic ||
        X.posters?.[r.sha] ||
        r.pic ||
        prefabSources(i).find((x) => x.source.pic)?.source.pic,
    ) ||
    (D.previews?.[path]
      ? "/prefab/" + D.previews[path]
      : k === "Текстура" && n < 70000000
        ? "/pic/" + i
        : "")
  );
}
function recent(i) {
  return Date.now() / 1000 - A[i][4] < 14 * 86400;
}
function pretty(i) {
  return base(A[i][0])
    .replace(/\.[^.]+$/, "")
    .replace(/^vrmodels_store_/i, "")
    .replace(/[_+]/g, " ");
}
function tile(i) {
  let [path, k, n, o, t] = A[i],
    r = info(i),
    img = assetImg(i),
    s = remote(r.store),
    b =
      r.bases?.join(" · ") ||
      projectBase(P[o] || { path: "" }) ||
      "Без привязки";
  return (
    '<article class="card" role="button" tabindex="0" onclick="details(' +
    i +
    ')" onkeydown="if(event.key===\'Enter\'&&event.target===this)this.click()"><div class="art packArt">' +
    (img
      ? '<img loading="lazy" src="' + esc(img) + '" onerror="this.remove()">'
      : icon("box", 62)) +
    '</div><span class="chip">' +
    esc(category(r) || k) +
    '</span><button aria-label="В избранное" class="star ' +
    (starred.includes(path) ? "fav" : "") +
    '" onclick="event.stopPropagation();toggleStar(' +
    i +
    ')">' +
    icon("star") +
    '</button><div class="cardBody"><h3 title="' +
    esc(base(path)) +
    '" class="cut">' +
    esc(pretty(i)) +
    '</h3><p class="cut">' +
    esc(b) +
    '</p><div class="row"><small>' +
    size(n) +
    "</small><small>" +
    date(t).split(",")[0] +
    '</small><div class="space"></div>' +
    (newer(s.version, r.version)
      ? '<span class="pill accent">↑ ' + esc(s.version) + "</span>"
      : "") +
    (recent(i) ? '<span class="pill accent">Новое</span>' : "") +
    (s.url ? link(s.url, "") : "") +
    "</div></div></article>"
  );
}
function newer(a, b) {
  if (
    !a ||
    !b ||
    /^0\d/.test(b) ||
    !/^\d+(\.\d+){0,3}$/.test(a) ||
    !/^\d+(\.\d+){0,3}$/.test(b)
  )
    return false;
  let x = a.split("."),
    y = b.split(".");
  for (let i = 0; i < 4; i++) {
    let d = Number(x[i] || 0) - Number(y[i] || 0);
    if (d) return d > 0;
  }
  return false;
}
function gallery(i) {
  const r = info(i),
    s = remote(r.store),
    photos = [preview(s.pic), ...(s.gallery || []).map(preview)].filter(
      Boolean,
    ),
    pics = uniq([
      ...album(i).own,
      localStorage["cover:" + A[i][0]],
      ...photos,
      ...(photos.length
        ? []
        : [
            baseAssetImg(i),
            preview(X.posters?.[r.sha]),
            preview(r.pic),
            ...Object.values(X.prefabs?.[r.sha] || {}).map((x) =>
              preview(x.pic),
            ),
          ]),
    ])
      .filter((x) => x && !album(i).hidden.includes(x))
      .slice(0, 64);
  if (!pics.length)
    return `<div class="noArt">${fileBadge(A[i][0])}<p>Добавить обложку</p>${photoSlot(i)}${album(i).hidden.length ? btn("Вернуть фото автора", "saveAlbum(" + i + ",{...album(" + i + "),hidden:[]})") : ""}</div>`;
  return `<div class="gallery" tabindex="0"><div class="frame"><img alt="Открыть превью" onclick="zoomPhoto(${i})" src="${esc(pics[0])}">${pics.length > 1 ? '<button aria-label="Назад по галерее" onclick="slideArt(-1)">‹</button><button aria-label="Следующее превью" onclick="slideArt(1)">›</button>' : ""}<small>1 / ${pics.length}</small></div><div class="photoStrip"><div class="reel">${pics.map((url, n) => `<button aria-label="Превью ${n + 1}" class="${n === 0 ? "on" : ""}" onclick="slideArt(0,${n})"><img loading="lazy" src="${esc(url)}"></button>`).join("")}</div>${photoSlot(i)}</div><div class="tools">${btn("Убрать это фото", "removePhoto(" + i + ")", "trash", "subtle")}${album(i).hidden.length ? btn("Вернуть фото автора", "saveAlbum(" + i + ",{...album(" + i + "),hidden:[]})") : ""}</div></div>`;
}
function slideArt(step, index) {
  let reel = m.querySelector(".reel");
  if (!reel) return;
  let frames = [...reel.children],
    n =
      index ??
      (frames.findIndex((el) => el.classList.contains("on")) +
        step +
        frames.length) %
        frames.length;
  frames.forEach((b, j) => b.classList.toggle("on", j === n));
  let selected = frames[n];
  m.querySelector(".frame img").src =
    selected.firstElementChild.getAttribute("src");
  m.querySelector(".frame small").textContent = n + 1 + " / " + frames.length;
  reel.scrollTo({
    left: selected.offsetLeft - (reel.clientWidth - selected.clientWidth) / 2,
    behavior: "smooth",
  });
}
m.addEventListener("keydown", (e) => {
  if (!m.querySelector(".reel") || e.target.matches("input,textarea,select"))
    return;
  if (["ArrowLeft", "ArrowRight"].includes(e.key)) {
    e.preventDefault();
    slideArt(e.key === "ArrowLeft" ? -1 : 1);
  }
});
function distributionPicker(i,group){
  if(!group||group.ids.length<2)return "";
  const label=group.kit?"Файл комплекта":"Версия или вариант";
  return `<label class="versionPick"><span>${icon("layers",16)} ${label} · ${group.ids.length}</span><select aria-label="${label}" title="Выбрать другой файл" onchange="details(Number(this.value))">${group.ids.map(j=>{
    const f=base(A[j][0]),v=info(j).version;
    const prefix=v&&!normalized(f).includes(normalized(v))?v+" · ":"";
    return '<option value="'+j+'" '+(i==j?'selected':'')+'>'+esc(prefix+f+" · "+size(A[j][2]))+'</option>';
  }).join("")}</select></label>`;
}
async function copyAssetPath(i){
  const text=A[i][0];
  try{await navigator.clipboard.writeText(text);toast("Путь скопирован")}
  catch{const input=document.createElement("textarea");input.value=text;m.appendChild(input);input.select();const ok=document.execCommand("copy");input.remove();toast(ok?"Путь скопирован":"Выдели путь и нажми Ctrl+C")}
}
function details(i) {
  const [path, k, n, o, t] = A[i],
    r = info(i),
    s = remote(r.store),
    family = products.find(
      (g) => !g.projectOnly && (g.ids.includes(+i)||g.copies?.includes(+i)),
    ),
    pack = k === "Пакет" && o == null,
    canDelete =
      o == null &&
      lower(path).replaceAll("\\","/").startsWith(lower(shelfDir).replaceAll("\\","/") + "/assets/") &&
      ["Пакет", "Архив"].includes(k);
  const B = (label, fn, glyph = "", cls = "") =>
    btn(label, fn + "(" + i + ")", glyph, cls);
  dialog(
    r.title || pretty(i),
    `<div class="assetSheet" data-path="${esc(path)}"><div class="visual">${gallery(i)}
 <div class="tools">${(pack && r.hasMesh!==false) || /\.fbx$/i.test(path) ? B("3D-превью", "viewer", "box") : ""}${link(s.url||r.page, attribution(r).market||"Gumroad")}</div></div>
 <div class="facts"><div class="tools"><span class="pill">${esc(category(r) || k)}</span><b>${esc(attribution(r).maker || "")}</b><span class="space"></span>${starBtn(starred.includes(path), "toggleStar(" + i + ");details(" + i + ")")}</div>
 ${distributionPicker(i,family)}
 <h3>${esc(r.bases?.join(" · ") || "")}</h3>
 <div class="statline">${[
   [size(n), "Размер"],
   [r.version || "—", "Версия"],
   [r.prefabs ?? "—", "Префабы"],
 ]
   .map(
     ([value, label]) =>
       `<div><b>${esc(value + "")}</b><small>${label}</small></div>`,
   )
   .join("")}</div>
 ${s.version ? `<p>У автора · ${esc(s.version)} ${newer(s.version, r.version) ? " · Есть обновление" : ""}</p>` : ""}
 <p class="blurb">${esc(r.description || s.desc || "")}</p>
 ${r.broken && k!=="Архив" ? '<p role="alert">Файл не прошёл проверку целостности. Выбери другую версию или замени повреждённый файл.</p>' : ""}
 <div id="kitFiles"></div>
 <label class="noteEditor">${icon("pencil", 15)} Заметка<textarea onchange="noteSave(${i},this)" maxlength="1200" placeholder="Описание, особенности установки…">${esc(notes[path] || "")}</textarea></label>
 ${r.sha || r.customKey ? `<input class="tagInput" value="${esc((r.tags || []).join(", "))}" placeholder="Теги через запятую" onchange="tagSave(${i},this)">` : ""}
 </div></div>
 <div class="filePlace"><div class="pathHeader">Расположение файла <span>${date(t)}</span></div><div class="pathLine"><code>${esc(path)}</code>${btn("Копировать путь","copyAssetPath("+i+")","", "copyFile")}</div>
 ${family?.copies?.length?'<details><summary>Другие расположения · '+family.copies.length+'</summary>'+family.copies.map(j=>'<div class="pathLine"><code>'+esc(A[j][0])+'</code>'+btn("Показать в папке","api(\'show/"+j+"\')","folder","",true)+'</div>').join("")+'</details>':""}</div>
 <div class="sheetActions">
 ${btn("Показать в папке", "api('show/" + i + "')", "folder","",true)}
 ${["Пакет","Архив"].includes(k) ? btn("Состав","inspect("+i+")","layers","",true) : ""}
 ${r.sha ? btn("Изменить ссылку и данные","editMeta("+i+")","pencil","",true) : ""}
 ${dup ? B("Сравнить", "compareGroup") : ""}
 ${canDelete ? btn("Удалить из библиотеки", "confirmJob('trash/" + i + "','Убрать из библиотеки?','Файл переместится в корзину Shelf. Проекты останутся без изменений.')", "trash", "danger",true) : ""}
 <span class="space"></span>${pack && !r.broken ? B("Добавить в проект", "choose", "plus", "primary") + (usageMap.get(r.sha)?.size ? btn("Убрать из проекта", "choose(" + i + ",'bundle')", "trash", "danger") : "") : ""}</div>`,
  );
  if (o==null && ["Пакет","Архив"].includes(k)) loadKit(i);
  if (r.sha || r.customKey) {
    const title = m.querySelector("h2");
    title.innerHTML = btn(
      r.title || pretty(i),
      "editTitle(" + i + ")",
      "pencil",
      "renameTitle",
    );
  }
  prepareSwipe();
}
function prepareSwipe() {
  let frame = m.querySelector(".frame"),
    start;
  if (frame) {
    frame.onpointerdown = (e) => {
      start = e.clientX;
    };
    frame.onpointerup = (e) => {
      if (start != null && Math.abs(start - e.clientX) > 45)
        slideArt(start > e.clientX ? 1 : -1);
      start = null;
    };
  }
}
function selector(values, val, field, placeholder) {
  return (
    '<select aria-label="' +
    placeholder +
    '" onchange="' +
    field +
    '=this.value;page=0;render()"><option value="">' +
    placeholder +
    "</option>" +
    values
      .map(
        (x) =>
          "<option " +
          (val === x ? "selected" : "") +
          ">" +
          esc(x) +
          "</option>",
      )
      .join("") +
    "</select>"
  );
}
function flag(key, state, t) {
  return (
    '<button class="' +
    (state ? "on" : "") +
    '" onclick="' +
    key +
    "=!" +
    key +
    ';page=0;render()">' +
    t +
    "</button>"
  );
}
function rawAssets() {
  let list = [],
    catalog = Object.values(X.catalog),
    bases = [...new Set(catalog.flatMap((x) => x.bases || []))].sort(),
    types = [...new Set(catalog.map(category))].filter(Boolean).sort();
  A.forEach(([p, k, n, o], i) => {
    if (
      (assetKind === "Библиотека"
        ? !(
            o == null &&
            ["Пакет", "Архив"].includes(k) &&
            lower(p).replaceAll("\\","/").startsWith(lower(shelfDir).replaceAll("\\","/") + "/assets/")
          )
        : assetKind !== "Все типы" && k !== assetKind) ||
      (scope !== "all" &&
        (scope === "external" ? o != null : o !== Number(scope))) ||
      (onlyFav && !starred.includes(p)) ||
      (onlyNew && !recent(i))
    )
      return;
    let r = info(i);
    if (
      (baseFilter &&
        !r.bases?.includes(baseFilter) &&
        !(o != null && projectBase(P[o]) === baseFilter)) ||
      (catFilter && category(r) !== catFilter)
    )
      return;
    if (
      !q.value ||
      match([p, notes[p], remote(r.store).name, r.bases, category(r)].join(" "))
    )
      list.push(i);
  });
  groups.clear();
  if (dup) {
    for (let i of list) {
      let k = keyOf(i);
      if (!groups.has(k)) groups.set(k, []);
      groups.get(k).push(i);
    }
    list = [...groups.values()].filter((g) => g.length > 1).map((g) => g[0]);
  }
  const factor = direction("assetSort");
  if (assetSort === "name") {
    let col = new Intl.Collator("ru", { numeric: true });
    let names = new Map(list.map((i) => [i, base(A[i][0])]));
    list.sort((i, j) => factor * col.compare(names.get(i), names.get(j)));
  } else {
    let idx = assetSort === "size" ? 2 : 4;
    list.sort((i, j) => factor * (A[j][idx] - A[i][idx]));
  }
  return (
    btn("К ассетам", "nav('assets')", "back", "floatCreate") +
    title("Файлы и дубли", "Пакеты, архивы и файлы проектов") +
    '<div class="tools"><select onchange="assetKind=this.value;page=0;render()">' +
    options(["Библиотека", ...kinds], assetKind) +
    "</select>" +
    selector(bases, baseFilter, "baseFilter", "Все модели") +
    selector(types, catFilter, "catFilter", "Все категории") +
    '<select style="max-width:210px" onchange="scope=this.value;if(scope!==\'all\'&&assetKind===\'Библиотека\')assetKind=\'Все типы\';page=0;render()"><option value="all">Все источники</option><option value="external" ' +
    (scope === "external" ? "selected" : "") +
    ">Вне проектов</option>" +
    P.map(
      (p, i) =>
        '<option value="' +
        i +
        '" ' +
        (scope == i ? "selected" : "") +
        ">" +
        esc(p.name + (archived(p) ? " · архив" : "")) +
        "</option>",
    ).join("") +
    '</select></div><div class="tools">' +
    flag("onlyFav", onlyFav, "★ Избранные") +
    flag("onlyNew", onlyNew, "За 14 дней") +
    flag("dup", dup, "Дубли") +
    '<button onclick="sortLibrary()">Организовать</button>' +
    '<div class="space"></div>' +
    order("assetSort", assetSort) +
    views() +
    "</div>" +
    files(list)
  );
}
function confirmJob(path, t, desc) {
  if (busy) return toast("Дождись завершения текущей операции");
  dialog(
    t,
    "<p>" +
      esc(desc) +
      '</p><div class="tools"><button id="proceed" class="primary">Подтвердить</button><button onclick="m.close()">Отмена</button></div>',
  );
  $("proceed").onclick = () => job(path);
}
function backup(i, zip = false) {
  let p = P[i],
    n = ["Assets", "Packages", "ProjectSettings"].reduce(
      (t, k) => t + (p.sizes[k] || 0),
      0,
    );
  confirmJob(
    (zip ? "compress/" : "backup/") + i,
    (zip ? "Создать архив" : "Сохранить версию") + " · " + p.name,
    (zip
      ? "Создаст самостоятельный ZIP для переноса. Плотное сжатие занимает больше времени."
      : "Первая версия сохраняет проект, следующие — изменения. Одинаковые версии не дублируются. Размер проекта до сжатия · " +
        size(n) +
        ".") +
      " Войдут Assets, Packages и ProjectSettings. Можно оставить Unity открытой. Сначала сохрани сцену. Если файлы изменятся во время записи, версия не будет опубликована.",
  );
}
let versionsByProject = {};
async function readVersions() {
  const projects = P,
    rows = await api("versions");
  if (P !== projects) return;
  versionsByProject = Object.fromEntries(
    P.map((p, i) => [p.path, rows[i] || []]),
  );
  if (mode === "copies") render(true);
}
function backupInfo(p) {
  const h = versionsByProject[p.path];
  return !h
    ? "…"
    : h.length
      ? `<b>${size(h.reduce((n, x) => n + x[1], 0))}</b><p>Версия ${versionTag(h[0][3] || 1)} · ${date(h[0][0])}</p>`
      : "Нет версий";
}
function hist(i, h) {
  versionsByProject[P[i].path] = h;
  const whyNames = {
    fast: "Без сжатия",
    quick: "Быстрое сжатие",
    compressed: "Плотное сжатие",
    vpm: "Перед пакетами",
    scheduled: "Автобекап",
    auto: "Перед откатом",
    partial: "Перед точечным откатом",
    manual: "Вручную",
  };
  return (
    `<div id="sinceBackup"></div><div class="historyHeader"><b>Версии · ${h.length} · ${size(h.reduce((n, x) => n + x[1], 0))}</b>${btn("Действия с ассетами", "changesFor(" + i + ")", "history")}</div>` +
    h
      .map(
        ([t, n, ext, no, why, parent], idx) =>
          `<div class="versionLine">${coverUrl(i) ? `<img class="versionThumb" src="${esc(coverUrl(i))}">` : icon("save", 24)}<div class="space"><b>Версия ${versionTag(no || h.length - idx)}</b><p>${date(t)}${why === "scheduled" ? " · Автобекап" : parent ? " · от " + projectVersion(P[i], parent) : ["auto", "vpm", "partial"].includes(why) ? " · " + whyNames[why] : ""}</p></div><small>${size(n)}</small>${ext !== "7z" ? btn("Изменения", "diffOpen(" + i + "," + t + ")", "layers") : ""}${btn("Вернуть версию", (ext === "7z" ? "switchVersion" : "restoreReview") + "(" + i + "," + t + ")", "history", "add")}<details class="versionMenu"><summary title="Другие действия">•••</summary><div>${btn("Извлечь отдельно", `confirmJob('restore/${i}/${t}','Извлечь отдельно?','Проект останется без изменений.')`, "folder")}${h.some((row) => row[5] === t) ? "<small>Нужен для других версий</small>" : btn("Удалить бекап", `confirmJob('discard/${i}/${t}','Удалить бекап от ${date(t)}?','Этот архив будет удалён безвозвратно.')`, "trash", "danger")}</div></details></div>`,
      )
      .join("") +
    (h.length ? "" : "<p>Здесь появится первая сохранённая версия.</p>")
  );
}
document.addEventListener("click", (e) =>
  document.querySelectorAll(".versionMenu[open]").forEach((x) => {
    if (!x.contains(e.target)) x.open = false;
  }),
);
function switchVersion(i, t) {
  confirmJob(
    "switch/" + i + "/" + t,
    "Откатить " + P[i].name + " к " + date(t) + "?",
    "Закрой Unity. Сначала Shelf проверит выбранный архив и сохранит текущую версию в новый ZIP. Затем заменит Assets, Packages и ProjectSettings. На диске должно хватить места для обеих версий.",
  );
}
async function job(path) {
  if (busy) return;
  m.close();
  busy = true;
  $("refresh").disabled = true;
  $("progress").hidden = false;
  $("progress").textContent = /^(backup|compress)\//.test(path)
    ? "Сохраняю и проверяю файлы в фоне · " +
      P[+path.split("/")[1]].name +
      " · Можно работать в других разделах"
    : "Выполняется операция. Оставь Shelf открытым до завершения…";
  let refresh = false;
  const saving = /^(backup|compress)\//.test(path),
    subject = saving ? P[+path.split("/")[1]].name : "";
  let timer = saving
    ? setInterval(async () => {
        try {
          let status = await api("batchstatus");
          if (timer && status)
            $("progress").textContent = subject + " · " + status;
        } catch {}
      }, 700)
    : null;
  try {
    let result = await api(path);
    if (/^(backup|compress|discard|switch)\//.test(path)) await readVersions();
    if (path === "repos" || path.startsWith("repoadd/"))
      repo = await api("listing");
    refresh = /^(vpm|switch|trash)\//.test(path);
    if (!refresh) render(true);
    if (saving) {
      mirrorBackups();
      const existing = versionsByProject[P[+path.split("/")[1]].path]?.find(
        (x) => x[0] === result.existing,
      );
      toast(
        result.unchanged
          ? "Уже сохранено · " +
              (existing?.[3] ? "v" + existing[3] : date(result.existing)) +
              " · Дубликат не создан"
          : "Сохранена версия " +
              versionTag(result.version) +
              " · " +
              size(result.bytes),
      );
    } else
      toast(typeof result === "string" ? "Извлечено в " + result : "Готово");
  } catch (e) {
    dialog("Операция прервана", "<p>" + esc(e.message) + "</p>");
  } finally {
    busy = false;
    $("refresh").disabled = false;
    clearInterval(timer);
    timer = null;
    $("progress").hidden = true;
  }
  if (refresh) await scan();
}
function vpmAction(i, op, name) {
  let ver =
    $("ver-" + name)?.value ||
    repo[name]?.version ||
    repo[name]?.versions?.[0] ||
    "";
  let vs = repo[name]?.versions || [],
    old = vs.indexOf(P[i].packages[name]);
  if (
    op === "upgrade" &&
    (old < 0 ? newer(P[i].packages[name], ver) : old < vs.indexOf(ver))
  )
    op = "downgrade";
  reviewPackages(
    i,
    [op, name, op === "remove" || op === "resolve" ? "" : ver].join("~"),
  );
}
function breakdown(p) {
  const entries = Object.entries(p.stats || {}).map(([k, [count, n]]) => [
    k,
    n,
    count,
  ]);
  const folders = Object.entries(p.sizes);
  function meters(title, rows) {
    rows.sort((a, b) => b[1] - a[1]);
    const max = rows[0]?.[1] || 1;
    const cells = rows.map(
      ([k, n, c]) =>
        `<div class="meter"><span>${esc(k)} ${c ? `<small>· ${num(c)}</small>` : ""}</span><b>${size(n)}</b><i style="width:${(100 * n) / max}%"></i></div>`,
    );
    return `<section><h3>${title}</h3>${cells.slice(0, 6).join("")}${rows.length > 6 ? `<details><summary>Ещё · ${rows.length - 6}</summary>${cells.slice(6).join("")}</details>` : ""}</section>`;
  }
  return `<div class="storageGrid">${meters("Типы файлов", entries)}${meters("Папки", folders)}</div>`;
}
let matched = new Map();
function mapPrefabs() {
  matched.clear();
  for (let [path, row] of Object.entries(X.catalog)) {
    const members = X.prefabs?.[row.sha] || {};
    for (let [g, source] of Object.entries(members)) {
      if (!matched.has(g)) matched.set(g, []);
      matched.get(g).push({ path, row, source });
    }
  }
}
function prefabSources(i) {
  let owner = A[i][3],
    g = P[owner]?.ids?.[i];
  return matched.get(g) || [];
}
function matchingProjects(r) {
  if (!r.sha) return "";
  let files = usageMap.get(r.sha);
  if (!files?.size) return "";
  const members = X.prefabs[r.sha] || {},
    total = Object.keys(members).length;
  let list = [...files]
    .map(([i, n]) => {
      let p = P[i];
      let same = 0,
        changed = 0;
      const seen = new Set();
      for (const [j, key] of Object.entries(p.ids || {})) {
        const source = members[key]?.sha,
          local = p.hashes?.[j];
        if (!source || !local || seen.has(key)) continue;
        seen.add(key);
        if (source === local) same++;
        else changed++;
      }
      const label = [
        "Префабы " + n + " из " + total,
        same && "совпадают " + same,
        changed && "отличаются " + changed,
        n > seen.size && "не проверено " + (n - seen.size),
      ]
        .filter(Boolean)
        .join(" · ");
      return (
        '<button class="projectMatch" title="' +
        esc(p.path) +
        '" onclick="m.close();openProject(' +
        i +
        ',1)">' +
        esc(p.name) +
        "<small>" +
        label +
        "</small></button>"
      );
    })
    .join("");
  return list
    ? "<details open><summary>В проектах · " +
        files.size +
        '</summary><div class="matchRows">' +
        list +
        "</div></details>"
    : "";
}
async function loadDrives() {
  const target = $("diskSummary");
  if (!target) return;
  try {
    const rows = await api("inbox/disks");
    target.innerHTML =
      rows
        .map((d) => {
          const used = d.projects + d.assets + d.backups;
          return `<div class="driveLine"><div class="row"><b class="space">${icon("disk")} Диск ${esc(d.name)} · ${size(used)}</b><small>Свободно ${size(d.free)} из ${size(d.total)}</small></div>
 <div class="driveBar">${[d.projects, d.assets, d.backups].map((n) => '<i style="width:' + (100 * n) / Math.max(1, used) + '%"></i>').join("")}</div>
 <div class="driveLegend"><span>Проекты · ${size(d.projects)}</span><span>Ассеты · ${size(d.assets)}</span><span>Бекапы · ${size(d.backups)}</span></div></div>`;
        })
        .join("") +
      `<div class="tools"><button class="primary" onclick="previewDrive(true)">${icon("folder")} Собрать на одном диске</button><button onclick="editSource()">${icon("plus")} Подключить папку</button><button onclick="switchLibrary()">Перенести с бекапами</button></div><div id="mountInfo"></div>`;
    await mountInfo();
  } catch (e) {
    target.textContent = e.message;
  }
}
async function previewDrive(pick) {
  try {
    if (busy || inboxBusy) return toast("Дождись завершения текущей операции");
    toast("Проверяю папки и свободное место…");
    const plan = await api(pick ? "inbox/destination" : "inbox/mergeplan");
    if (!plan) return;
    const can = plan.items.length && plan.free > plan.needed + 67108864;
    dialog(
      "Перенос библиотеки",
      `<div class="preferences">
     <h3 class="wrap">${esc(plan.root)}\\VRC Shelf</h3>
     <p>${plan.items.length} объектов · ${size(plan.items.reduce((s, x) => s + x.size, 0))} · Свободно ${size(plan.free)}</p>
     <div class="layoutRows">${plan.items.map((x) => '<div class="layoutPair"><b>' + esc(x.src) + "</b><span>→ " + esc(x.dst) + "</span></div>").join("")}</div>
     ${plan.skipped.length ? "<details><summary>Останутся на месте · " + plan.skipped.length + '</summary><div class="layoutRows">' + plan.skipped.map(([path, reason]) => '<p class="wrap">' + esc(path) + " · " + esc(reason) + "</p>").join("") + "</div></details>" : ""}
     <p>${can ? "Оригиналы из списка будут перенесены. Между дисками копии проверяются по SHA-256 до удаления исходников. Пути в Unity Hub и VCC могут потребовать обновления. Бекапы останутся на прежнем диске." : plan.items.length ? "Недостаточно места." : "Нет доступных объектов для переноса."}</p>
     <div class="tools">${can ? '<button class="primary" id="startTransfer" onclick="moveDrive()">Подтвердить перенос</button>' : ""}<button onclick="m.close()">Оставить как есть</button></div></div>`,
    );
  } catch (e) {
    toast(e.message);
  }
}
async function moveDrive() {
  const b = $("startTransfer");
  b.disabled = true;
  b.textContent = "Переношу и проверяю…";
  let message;
  try {
    const n = await api("inbox/consolidate");
    message = "Перенесено · " + n;
  } catch (e) {
    message = "Перенос остановлен · " + e.message;
  }
  if (b.isConnected) m.close();
  await scan();
  toast(message);
}
async function sortLibrary(auto = false) {
  try {
    const plan = await api("inbox/layout");
    if (auto && (m.open || !plan.count || localStorage.layoutSeen)) return;
    localStorage.layoutSeen = "yes";
    const count = plan.moves.length;
    const rows = plan.moves
      .map(
        ([name, group]) =>
          '<div class="layoutPair"><b>' +
          esc(name) +
          "</b><span>→ " +
          esc(group) +
          "</span></div>",
      )
      .join("");
    dialog(
      "Как организовать библиотеку?",
      `
      <div class="preferences">
      <p class="wrap">${esc(D.root)}</p>
      <h3>Проекты · ${plan.projects}　 Ассеты · ${plan.count - plan.projects}</h3>
      <p>${plan.count ? "Проекты соберём в Projects, ассеты — в Assets по модели и типу." : "Вне структуры Shelf пока нет файлов для сортировки."}</p>
      <div class="layoutOptions" style="display:${plan.count ? "grid" : "none"}">
      <label><input type="radio" name="arrange" checked onchange="layoutMode(false)"><span><b>Создать ярлыки</b><small>Все оригиналы останутся на месте.</small></span></label>
      ${count ? '<label><input type="radio" name="arrange" id="allowMove" onchange="layoutMode(true)"><span><b>Перенести на диске · ' + count + "</b><small>Целиком перенести закрытые проекты и отдельные пакеты. Для остальных создать ярлыки.</small></span></label>" : ""}
      </div>
      <div id="movePreview" hidden><p>Пути изменятся. Возможно, проекты придётся снова добавить в Unity Hub и VCC. Проекты с бекапами Shelf остаются на месте.</p><div class="layoutRows">${rows}</div></div>
      <div class="tools">${plan.count ? '<button class="primary" id="layoutSubmit" onclick="applyLayout()">Создать ярлыки</button>' : ""}
      <button onclick="api('inbox/location')">Открыть папку</button>
      <button onclick="m.close()">Пропустить</button></div></div>`,
    );
  } catch (e) {
    toast(e.message);
  }
}

function layoutMode(move) {
  $("movePreview").hidden = !move;
  $("layoutSubmit").textContent = move
    ? "Перенести на диске"
    : "Создать ярлыки";
}
async function applyLayout() {
  const moving = !!$("allowMove")?.checked;
  const submit = $("layoutSubmit");
  submit.disabled = true;
  submit.textContent = "Выполняю…";
  try {
    const result = await api("inbox/" + (moving ? "relocate" : "links"));
    if ($("layoutSubmit") === submit) m.close();
    if (result.moved) await scan();
    toast("Новых ярлыков · " + result.links + "  Перенесено · " + result.moved);
  } catch (e) {
    submit.disabled = false;
    submit.textContent = "Повторить";
    toast(e.message);
    if (moving) await scan();
  }
}

function launchEditor(i) {
  let p = P[i];
  confirmJob(
    "unity/" + i,
    "Открыть в Unity " + p.version + "?",
    p.path +
      " · Убедись, что проект не открыт в другом редакторе. Unity может запустить импорт ассетов и скрипты проекта.",
  );
}

function pickArt(i) {
  customPath = A[i][0];
  if (localStorage["cover:" + customPath]) {
    localStorage.removeItem("cover:" + customPath);
    details(i);
    render(true);
    return;
  }
  $("cover").click();
}

let diffState;
const diffLabels = { add: "Добавлено", drop: "Убрано", change: "Изменено" };
async function diffRequest(s, op, data = {}) {
  if (s.when !== D.when || P[s.i]?.path !== s.path)
    throw Error("Каталог обновился. Открой сравнение заново.");
  const r = await fetch("/diff/" + s.i, {
    method: "POST",
    headers: { "X-Shelf": String(s.when), "Content-Type": "application/json" },
    body: JSON.stringify({ op, source: s.a, target: s.b, ...data }),
  });
  const value = await r.json();
  if (value.error) throw Error(value.error);
  return value;
}
function diffOpen(i, t, liveOnly = false) {
  if (busy) {
    const path = P[i].path;
    dialog(
      "Сравнение версий",
      '<p id="diffWait">Жду окончания текущей операции. Сравнение откроется автоматически…</p>',
    );
    const wait = $("diffWait");
    const id = setInterval(() => {
      if (!wait.isConnected || !m.open) return clearInterval(id);
      if (busy) return;
      clearInterval(id);
      const next = P.findIndex((x) => x.path === path);
      if (next < 0 || !versionsByProject[path]?.some((x) => x[0] === t)) {
        wait.textContent = "Версия недоступна";
        return;
      }
      diffOpen(next, t, liveOnly);
    }, 400);
    return;
  }
  const p = P[i],
    versions = versionsByProject[p.path].filter((x) => x[2] !== "7z"),
    at = versions.findIndex((x) => x[0] === t);
  const s = (diffState = {
    i,
    path: p.path,
    when: D.when,
    versions,
    a: t,
    b: liveOnly ? 0 : versions[at - 1]?.[0] || 0,
    rows: [],
    picked: new Set(),
    kind: "",
    q: "",
    page: 0,
    allow: false,
  });
  diffShell(s);
  diffLoad();
}
function diffTitle(s, t) {
  let v = s.versions.find((x) => x[0] === t);
  return v
    ? "Версия " + versionTag(v[3] || 1) + " · " + date(t)
    : "Текущий проект";
}
function diffShell(s) {
  const options = (t) =>
    s.versions
      .map(
        (v) =>
          `<option value="${v[0]}" ${v[0] === t ? "selected" : ""}>${diffTitle(s, v[0])}</option>`,
      )
      .join("");
  dialog(
    "Сравнить версии · " + P[s.i].name,
    `<div class="diff"><div class="diffSides"><div>А · Версия для восстановления<select id="diffA" onchange="diffLoad()">${options(s.a)}</select></div><button id="diffSwap" title="Поменять версии местами" onclick="diffSwap()">⇄</button><div>Б · С чем сравнить<select id="diffB" onchange="diffLoad()"><option value="0">Текущий проект</option>${options(s.b)}</select></div></div><div id="diffBody"></div></div>`,
  );
}
function diffSwap() {
  const a = $("diffA"),
    b = $("diffB");
  if (+b.value) {
    [a.value, b.value] = [b.value, a.value];
    diffLoad();
  }
}
async function diffLoad(full = false) {
  let s = diffState,
    body = $("diffBody");
  s.group = "";
  s.groupMode = "asset";

  s.deps = true;
  s.a = +$("diffA").value;
  s.b = +$("diffB").value;
  $("diffSwap").disabled = !s.b;
  s.picked.clear();
  s.kind = s.q = "";
  s.page = 0;
  s.allow = false;
  if (s.a === s.b) {
    body.textContent = "Выбери разные версии.";
    return;
  }
  body.textContent = s.b
    ? "Читаю списки файлов из архивов…"
    : "Проверяю изменённые файлы на диске…";
  $("diffSwap").disabled = $("diffA").disabled = $("diffB").disabled = true;
  try {
    const start = performance.now();
    s.rows = await diffRequest(s, "list", { full });
    s.duration = ((performance.now() - start) / 1000).toFixed(2);
    s.full = full;
    if (body.isConnected) diffContent(s);
  } catch (e) {
    body.textContent = e.message;
  } finally {
    if (body.isConnected) {
      $("diffSwap").disabled = !s.b;
      $("diffA").disabled = $("diffB").disabled = false;
    }
  }
}
function diffContent(s) {
  const body = $("diffBody");
  if (!s.rows.length) {
    body.innerHTML = `<div class="panel">Изменений нет · ${s.duration} с</div>${diffHint(s)}`;
    return;
  }
  const canRemove = s.rows.some(
    (x) => x[1] === "add" && diffEnabled({ allow: true }, x),
  );
  body.innerHTML = `<div class="tools" id="diffKinds"></div><div class="tools"><select id="groupMode" onchange="diffState.groupMode=this.value;diffState.group='';diffState.page=0;diffDraw()">${["asset", "folder", "flat"].map((x, i) => `<option value="${x}" ${s.groupMode === x ? "selected" : ""}>${["По ассетам", "По папкам", "Все файлы"][i]}</option>`).join("")}</select><input type="search" class="space" id="diffSearch" placeholder="Поиск по папке, имени или расширению" value="${esc(s.q)}" oninput="diffState.q=this.value;diffState.page=0;diffDraw()"></div><div class="tools"><span id="groupBack"></span><button onclick="diffPick(true)">Выбрать найденные</button><button onclick="diffPick(false)">Снять выбор</button><span class="space"></span><span id="diffPages"></span></div>${s.rows.some((x) => x[1] === "add" && /\.temp\//i.test(x[0])) ? '<p class="issue">Старые версии могли пропускать папки .temp. Их удаление заблокировано.</p>' : ""}
 ${canRemove ? `<label class="diffCheck"><input type="checkbox" ${s.allow ? "checked" : ""} onchange="diffState.allow=this.checked;diffState.picked.clear();diffDraw()">Разрешить убрать файлы, которых нет в А</label>` : ""}
 <div id="diffRows"></div>
 <div class="diffFoot"><label class="diffCheck"><input type="checkbox" ${s.deps ? "checked" : ""} onchange="diffState.deps=this.checked">С зависимостями</label><span id="diffTotal" class="space"></span><button class="primary" id="diffPlan" onclick="diffReview()">Проверить откат</button></div>
 ${diffHint(s)}`;
  diffDraw();
}
function diffEnabled(s, [n, k, , , meta, folder]) {
  return (
    !folder &&
    (k !== "add" ||
      (s.allow &&
        !/\.temp\//i.test(n) &&
        n !== "ProjectSettings/ProjectVersion.txt"))
  );
}
function diffPick(on) {
  let s = diffState;
  if (!on) s.picked.clear();
  else for (let i of s.matches) if (diffEnabled(s, s.rows[i])) s.picked.add(i);
  diffDraw();
}
function diffTotal() {
  const s = diffState;
  $("diffTotal").textContent =
    "Выбрано " +
    s.picked.size +
    " · из А " +
    size([...s.picked].reduce((n, i) => n + s.rows[i][2], 0));
  $("diffPlan").disabled = !s.picked.size || s.picked.size > 5000;
}

function diffHint(s) {
  return `<p>А → Б · ${s.duration} с · Откат из А на диск. ${s.b ? "" : s.full ? "Все суммы пересчитаны." : "Кэш по размеру и времени. " + btn("Полная сверка", "diffLoad(true)")}</p>`;
}
function diffGroup(n, mode) {
  const path = n.split("/"),
    dir = path.slice(0, -1).join("/");
  if (mode === "folder") return dir;
  if (path[0] === "Packages")
    return "Пакеты · " + (path.length > 2 ? path[1] : "Конфигурация");
  if (path[0] === "ProjectSettings") return "Настройки проекта";
  if (/\/\(B\)Dracky(?:\/|$)/i.test(n)) return "Dracky";
  if (/\/\(C\)Tappy(?:\/|$)/i.test(n)) return "Tappy";
  if (/(?:^|[\s_\/-])(?:JaS|Just A Slit)(?:[\s_\/.-]|$)/i.test(n))
    return "JaS · DrowsyFirefox";
  if (/\/Bonk\//i.test(n)) return "Bonk!";
  if (/\/_PoiyomiShaders\//i.test(n)) return "Poiyomi";
  return path.length > 2
    ? path[1] +
        (/^\d+[_ -]/.test(path[1]) && path.length > 3 ? " / " + path[2] : "")
    : "Assets";
}
function selectDiffGroup(i, on) {
  for (let j of diffState.sections[i][1])
    if (diffEnabled(diffState, diffState.rows[j]))
      diffState.picked[on ? "add" : "delete"](j);
  diffTotal();
}
function diffDraw() {
  let s = diffState;
  $("diffKinds").innerHTML = Object.entries({ "": "Все", ...diffLabels })
    .map(([k, title]) =>
      btn(
        title + " · " + s.rows.filter((x) => !k || x[1] === k).length,
        "diffState.kind='" + k + "';diffState.page=0;diffDraw()",
        "",
        s.kind === k ? "on" : "",
      ),
    )
    .join("");

  const grouped = s.groupMode !== "flat",
    overview = grouped && !s.group;
  let groups = new Map();
  s.matches = [];
  s.rows.forEach(([n, k], i) => {
    const g = grouped ? diffGroup(n, s.groupMode) : "";
    if (
      (s.group && g !== s.group) ||
      (s.kind && s.kind !== k) ||
      !lower(n + " " + g).includes(lower(s.q))
    )
      return;
    if (!groups.has(g)) groups.set(g, []);
    groups.get(g).push(i);
    s.matches.push(i);
  });
  s.sections = [...groups].sort((a, b) => b[1].length - a[1].length);
  $("groupBack").innerHTML = s.group
    ? btn(
        "Назад · " + s.group,
        "diffState.group='';diffState.page=0;diffDraw()",
        "back",
      )
    : "";
  let list = overview ? s.sections : s.matches;
  s.page = Math.max(0, Math.min(s.page, Math.ceil(list.length / 40) - 1));
  const start = s.page * 40;
  $("diffPages").innerHTML = pager(list.length, 40, true);
  $("diffRows").innerHTML =
    list
      .slice(start, start + 40)
      .map((i, index) => {
        if (overview) {
          const [name, ids] = i,
            eligible = ids.filter((j) => diffEnabled(s, s.rows[j])),
            total = ids.reduce((t, j) => t + s.rows[j][2], 0);
          return `<div class="diffRow diffGroup"><input type="checkbox" aria-label="Выбрать группу ${esc(name)}" ${!eligible.length ? "disabled" : eligible.every((j) => s.picked.has(j)) ? "checked" : ""} onchange="selectDiffGroup(${index + start},this.checked)"><button class="space" onclick="diffState.group=diffState.sections[${index + start}][0];diffState.page=0;diffDraw()">${icon("folder", 17)}<span>${esc(name)}<small>${ids.length} записей · в А ${size(total)}</small></span><b>›</b></button></div>`;
        }
        const [n, k, a, b, meta, folder] = s.rows[i];
        return `<div class="diffRow"><label class="diffCheck"><input type="checkbox" ${diffEnabled(s, s.rows[i]) ? "" : "disabled"} ${s.picked.has(i) ? "checked" : ""} onchange="diffState.picked[this.checked?'add':'delete'](${i});diffTotal()"><span class="space"><b>${esc(n.split("/").pop())}</b><small>${esc(n.slice(0, n.lastIndexOf("/")))}${folder ? " · метаданные папки" : ""}</small></span></label><div class="${k}">${diffLabels[k]}<small>${k === "add" ? "—" : size(a)} → ${k === "drop" ? "—" : size(b)}</small></div>${/\.(prefab|unity)$/i.test(n) ? btn("Объекты", "diffLines(" + i + ",false,true)") : ""}${!folder ? btn("Diff", "diffLines(" + i + ",false)") : ""}${meta ? btn(".meta", "diffLines(" + i + ",true)") : ""}</div>`;
      })
      .join("") || "<p>Совпадений нет</p>";
  $("diffRows").scrollTop = 0;
  diffTotal();
}
function diffBack() {
  diffShell(diffState);
  diffContent(diffState);
}
async function diffLines(i, meta, objects = false) {
  const s = diffState,
    n = s.rows[i][0] + (meta ? ".meta" : "");
  dialog(
    objects ? "Объекты и компоненты" : "Изменения строк",
    btn("К списку", "diffBack()") +
      `<p>${esc(n)}</p><p>${diffTitle(s, s.a)} → ${diffTitle(s, s.b)}</p><pre class="diffCode" id="diffCode">Сравниваю…</pre>`,
  );
  let box = $("diffCode");
  try {
    let lines = await diffRequest(s, objects ? "objects" : "text", { name: n });
    box.innerHTML = lines
      .map(
        (x) =>
          `<span class="${x.startsWith("+") ? "add" : x.startsWith("-") ? "drop" : ""}">${esc(x)}</span>`,
      )
      .join("\n");
  } catch (e) {
    box.textContent = e.message;
  }
}
async function diffReview(extra = null) {
  const s = diffState,
    data = { names: [...s.picked].map((i) => s.rows[i][0]), allow: s.allow };
  dialog(
    "Проверка отката",
    btn("К списку", "diffBack()") +
      '<div class="diff" id="diffReview">Сверяю с диском и проверяю ссылки…</div>',
  );
  let box = $("diffReview");
  try {
    let depSummary = "";
    if (s.deps && extra === null) {
      box.textContent = "Ищу связанные файлы в выбранной версии…";
      const deps = await diffRequest(s, "deps", data);
      if (!box.isConnected) return;
      const changed = new Set(deps.changed),
        entries = Object.entries(deps.files),
        local = entries
          .filter(([n]) => n.startsWith("Assets/"))
          .sort(([a], [b]) => Number(changed.has(b)) - Number(changed.has(a))),
        external = entries.filter(([n]) => !n.startsWith("Assets/"));
      if (entries.length || deps.unknown.length) {
        const bySource = new Map();
        for (const guid of deps.unknown) {
          const n = deps.sources[guid];
          if (!bySource.has(n)) bySource.set(n, []);
          bySource.get(n).push(guid);
        }
        box.innerHTML = `<h3>Зависимости · отличаются ${changed.size} из ${local.length} в Assets</h3><p>Выбрано вручную · ${data.names.length}. В план войдут только отличия от файлов на диске. Общие материалы могут влиять на другие аватары.</p>
        <div class="tools"><input type="search" class="space" id="depSearch" placeholder="Поиск по зависимостям"><button id="depChanged">Только отличия</button><button id="depAll">Все зависимости</button><button id="depNone">Только выбранное</button><small id="depCount"></small></div>
        <div class="checks" id="depList">${local.map(([n, parent], i) => `<label class="diffCheck"><input type="checkbox" ${changed.has(n) ? "checked" : ""} value="${i}"><span>${changed.has(n) ? '<b class="change">Отличается · </b>' : ""}${esc(n)}<small>Из файла · ${esc(parent)}</small></span></label>`).join("")}</div>
        ${external.length ? `<details><summary>Останутся в текущей версии · ${external.length} вне Assets</summary><div class="checks">${external.map(([n]) => esc(n)).join("<br>")}</div></details>` : ""}
        ${bySource.size ? `<details class="issue"><summary>Не найдены ссылки · ${deps.unknown.length} в ${bySource.size} файлах</summary><div class="checks">${[...bySource].map(([n, ids]) => `<details><summary>${esc(n)} · ${ids.length}</summary>${ids.map((x) => esc(x)).join("<br>")}</details>`).join("")}</div></details>` : ""}
        <button id="depContinue" class="primary">Сверить с проектом</button>`;
        const controls = [...box.querySelectorAll("#depList input")],
          picked = () =>
            controls.filter((x) => x.checked).map((x) => local[+x.value][0]);
        const refresh = () =>
          ($("depCount").textContent = "Включено · " + picked().length);
        for (const x of controls) x.onchange = refresh;
        $("depSearch").oninput = (event) => {
          const query = lower(event.target.value);
          for (const x of controls)
            x.parentElement.style.display = lower(
              local[+x.value].join(" "),
            ).includes(query)
              ? ""
              : "none";
        };
        $("depChanged").onclick = () => {
          controls.forEach(
            (x) => (x.checked = changed.has(local[+x.value][0])),
          );
          refresh();
        };
        $("depAll").onclick = () => {
          controls.forEach((x) => (x.checked = true));
          refresh();
        };
        $("depNone").onclick = () => {
          controls.forEach((x) => (x.checked = false));
          refresh();
        };
        $("depContinue").onclick = () =>
          diffReview({ names: picked(), unknown: deps.unknown.length });
        refresh();
        return;
      }
    }
    if (extra) {
      data.names.push(...extra.names);
      depSummary = `<p>Включено зависимостей · ${extra.names.length}. Нераспознанных ссылок · ${extra.unknown}.</p>`;
    }
    const plan = await diffRequest(s, "plan", data);
    if (!box.isConnected) return;
    const removed = plan.jobs.filter((x) => !x[2]).length;
    box.innerHTML = `${depSummary}${plan.shared.length ? `<details class="issue" open><summary>Используются за пределами выбора · ${plan.shared.length}</summary><div class="checks">${plan.shared.map(esc).join("<br>")}</div></details>` : ""}<h3>${esc(P[s.i].name)} ← ${diffTitle(s, s.a)}</h3><p>Фактические изменения на диске, включая .meta · ${plan.jobs.length}</p>
 <div class="checks">${plan.folders.map((n) => "<p>Создать папку · " + esc(n) + "</p>").join("")}${plan.jobs.map(([n, old, next]) => `<p><b class="${!next ? "drop" : old ? "change" : "add"}">${!next ? "Убрать" : old ? "Заменить" : "Вернуть"}</b>　${esc(n)}</p>`).join("")}</div>
 ${plan.blocked.length ? '<h3 class="issue">Откат заблокирован · используются ссылки</h3>' + plan.blocked.map((x) => "<p>" + esc(x) + "</p>").join("") : `<p>Закрой этот проект в Unity. Shelf сохранит текущую версию целиком и проверит её перед записью. Двоичные ссылки и загрузка из кода могут остаться незамеченными.</p><label class="diffCheck"><input type="checkbox" onchange="$('diffApply').disabled=!this.checked">Подтверждаю изменения${removed ? ", включая удаление " + removed + " файлов" : ""}</label><button class="primary" disabled id="diffApply">Откатить выбранное</button>`}`;
    if (!plan.blocked.length)
      $("diffApply").onclick = async () => {
        if (busy) return toast("Дождись завершения текущей операции");
        busy = true;
        m.close();
        $("refresh").disabled = true;
        $("progress").hidden = false;
        $("progress").textContent =
          "Повторная сверка, сохранение текущей версии и точечный откат…";
        let ok = false;
        try {
          const res = await diffRequest(s, "apply", {
            ...data,
            token: plan.token,
          });
          ok = true;
          toast(
            "Откат выполнен · исходное состояние сохранено в v" + res.version,
          );
        } catch (e) {
          dialog("Откат прерван", "<p>" + esc(e.message) + "</p>");
        } finally {
          busy = false;
          $("refresh").disabled = false;
          $("progress").hidden = true;
          await readVersions();
        }
        if (ok) await scan();
      };
  } catch (e) {
    box.textContent = e.message;
  }
}

const vaultApi = op => api("inbox/vault-"+op);
async function mirrorBackups(){
  try{
    const n=await vaultApi("tick");
    if(n)toast("Скопировано в облачную папку · "+n);
  }catch(e){toast("Локальная версия сохранена. Облако · "+e.message)}
}
async function mountInfo(action="status"){
  const el=$("mountInfo");if(!el)return;
  try{
    const d=await vaultApi(action);
    el.innerHTML=`<div class="driveLine"><div class="row"><b class="space">${icon("disk")} Облачная папка</b>
      ${d.root?btn("Отключить","mountInfo('disconnect')"):btn("Подключить","mountInfo('connect')","plus")}</div>
      <p class="wrap">${d.root?esc(d.root):"Выбери папку Google Drive, OneDrive или подключённого сетевого диска."}</p>
      ${!d.root?"":d.offline?"Диск недоступен":`<p>Свободно ${size(d.free)} из ${size(d.total)} · по данным файловой системы</p>
        <div class="tools">${btn("Открыть","browseMount()","folder","primary")}${btn("Скопировать бекапы","syncMount()","sync")}
        <label><input type="checkbox" ${d.auto?"checked":""} onchange="mountInfo('auto-'+Number(this.checked))"> Копировать после сохранения</label></div>
        <p>${d.last?"Последняя сверка · "+date(d.last)+" · ":""}Старые версии в облаке сохраняются. Отправкой на сервер управляет клиент диска.</p>`}</div>`;
  }catch(e){toast(e.message)}
}
async function syncMount(){
  toast("Проверяю бекапы…");
  try{const n=await vaultApi("sync");await mountInfo();toast("Скопировано в облачную папку · "+n)}catch(e){toast(e.message)}
}
async function browseMount(action="browse"){
  dialog("Облачная папка",'<p id="mountWait">Открываю…</p>');
  const wait=$("mountWait");
  try{
    const d=await vaultApi(action);
    if(!wait.isConnected||!m.open)return;
    const back=d.top?"":btn("Выше","browseMount('up')","back");
    dialog("Облачная папка",`<p class="wrap">${esc(d.path)}</p><div class="tools">${back}<input class="space" id="cloudFilter" placeholder="Поиск в папке">${btn("Загрузить файл","browseMount('send')","plus","primary")}</div><div id="mountList" style="overflow:auto;max-height:52vh"></div>`);
    function draw(){
      const q=lower($("cloudFilter").value);
      const list=$("mountList");list.innerHTML="";
      const rows=d.rows.filter(x=>lower(x.name).includes(q));let offset=0;
      function more(){
        list.insertAdjacentHTML("beforeend",rows.slice(offset,offset+100).map(x=>x.folder
          ?`<button class="treeRow" onclick="browseMount('enter-${x.id}')">${icon("folder")} ${esc(x.name)}</button>`
          :`<div class="treeRow">${icon("box")}<span class="space cut">${esc(x.name)}</span><small>${size(x.bytes)}</small>${x.allowed?btn("Скачать","getMounted('"+x.id+"')"):""}</div>`).join("")||"<p>Нет файлов</p>");
        offset+=100;if(offset<rows.length){let b=document.createElement("button");b.textContent="Ещё";b.onclick=()=>{b.remove();more()};list.append(b)}
      }more();
    }
    $("cloudFilter").oninput=draw;draw();
  }catch(e){if(wait.isConnected)wait.textContent=e.message}
}
async function getMounted(id){
  toast("Скачиваю и проверяю…");
  try{const result=await vaultApi("get-"+id);m.close();await scan();toast(result)}catch(e){toast(e.message)}
}
async function switchLibrary(){
  try{
    toast("Выбери пустую папку. Проверю файлы и свободное место.");
    const p=await vaultApi("plan");
    if(!p)return;
    dialog("Перенос с бекапами",`<p class="wrap">${esc(p.source)} → ${esc(p.target)}</p><h3>${size(p.bytes)} · свободно ${size(p.free)}</h3>
    <p>Вся основная папка, включая вложенные файлы и бекапы. Дополнительные папки останутся по прежним путям (${p.external}).</p>
    <p>После сверки SHA-256 Shelf переключится на новый диск. Исходная папка останется для отката. На время копирования закрой проекты и не меняй файлы.</p>
    ${p.free>p.bytes+67108864?'<button class="primary" id="startSwitch">Перенести и переключиться</button>':"Недостаточно места"}`);
    if($("startSwitch"))$("startSwitch").onclick=async e=>{
      e.target.disabled=true;e.target.textContent="Копирую и проверяю…";
      try{await vaultApi("switch-"+p.id);window.ipc.postMessage("restart")}
      catch(err){toast(err.message);m.close()}
    };
  }catch(e){toast(e.message)}
}
