Object.assign(paths, {
  list: "M3 5h2m4 0h12M3 12h2m4 0h12M3 19h2m4 0h12",
  plus: "M12 5v14M5 12h14",
  shirt: "M8 3 2 6l2 5 3-1v11h10V10l3 1 2-5-6-3a4 4 0 0 1-8 0Z",
  wand: "M4 20 17 7l-3-3L1 17zM10 8l3 3M5 2v5M2.5 4.5h5M19 13v7M15.5 16.5h7",
  tool: "M21 5a6 6 0 0 1-7 8L6 21a2 2 0 0 1-3-3l8-8a6 6 0 0 1 8-7l-4 4 2 2z",
  hair: "M4 19V10a8 8 0 0 1 16 0v9M4 13Q12 11 13 5Q15 11 20 12M8 15q4 9 8 0",
  tag: "M3 3h8l10 10-8 8L3 11zM8 8h.1",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l4 2",
  trash: "M3 6h18M6 6l1 15h10l1-15M9 6V3h6v3M10 10v7m4-7v7",
});
let products = [],
  published = false,
  previous = {},
  pkgTab = 0,
  beta = localStorage.beta === "yes",
  modelSort = localStorage.modelSort || "name";
const isModel = (g) => g.cat === cats[1],
  isStar = (g) => g.ids.concat(g.copies||[]).some((i) => starred.includes(A[i][0])),
  uniq = (a) => [...new Set(a.filter(Boolean))],
  coll = new Intl.Collator("ru", { numeric: true });

let presence = "",
  usageMap = new Map();
const verifiedInstalls = new Map(),
  installTick =
    '<svg width="15" height="15" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="7" fill="currentColor"/><path d="M4.6 8.1 7 10.4 11.6 5.6" fill="none" stroke="#102622" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7"/></svg>';
let census = null,
  censusPaths = [],
  coverageTimer,
  coverageSeq = 0;
function coverageRow(sha, j) {
  return census?.packages?.[sha]?.[1]?.[censusPaths[j]];
}
function coverageAvailable(sha, j) {
  return (
    !!census?.packages?.[sha] &&
    censusPaths[j] >= 0 &&
    !census.failed.includes(censusPaths[j])
  );
}
async function pollCoverage() {
  clearTimeout(coverageTimer);
  const seq = ++coverageSeq,
    when = D.when;
  try {
    const next = await api("coverage");
    if (seq !== coverageSeq || when !== D.when) return;
    if (next.failedWorker) {
      census = next;
      if (m.open && $("targetRows")) drawTargets();
      return;
    }
    if (next.when === when) {
      const changed =
        !census?.packages ||
        next.done !== census.done ||
        Object.keys(next.packages).length !==
          Object.keys(census.packages).length;
      census = next;
      censusPaths = P.map((p) => next.projects.indexOf(p.path));
      if (changed && products.length) {
        buildProducts();
        if (
          !m.open &&
          !busy &&
          (mode === "assets" ||
            mode === "fav" ||
            mode === "avatars" ||
            (mode === "project" && tab === 5))
        )
          render(true);
      }
      if (m.open && $("targetRows") && picking?.when === D.when) drawTargets();
      if (next.done) return;
    }
  } catch (e) {
    if (seq !== coverageSeq) return;
  }
  if (seq === coverageSeq)
    coverageTimer = setTimeout(
      pollCoverage,
      m.open && $("targetRows") ? 1500 : 4000,
    );
}
function priorityCheck(sha) {
  if (!sha || census?.packages?.[sha]) return;
  api("priority/" + sha).catch(() => {});
  pollCoverage();
}

let checkedIndex;
function installState(sha, j) {
  const key = sha + "|" + P[j].path;
  if (verifiedInstalls.has(key))
    return verifiedInstalls.get(key) === "none"
      ? ""
      : verifiedInstalls.get(key);
  if (coverageAvailable(sha, j)) {
    const row = coverageRow(sha, j);
    return !row ? "" : row[2] ? "conflict" : row[1] ? "part" : "full";
  }
  return usageMap.get(sha)?.has(j) ? "pending" : "";
}
function indexUsage() {
  if (checkedIndex !== D.when) {
    verifiedInstalls.clear();
    checkedIndex = D.when;
    census = null;
    censusPaths = [];
    pollCoverage();
  }
  usageMap.clear();
  let refs = new Map();
  P.forEach((p, i) => {
    for (let guid of Object.values(p.ids || {})) {
      if (!refs.has(guid)) refs.set(guid, new Set());
      refs.get(guid).add(i);
    }
  });
  for (let [sha, files] of Object.entries(X.prefabs || {})) {
    let counts = new Map();
    for (let guid of Object.keys(files))
      for (let i of refs.get(guid) || [])
        counts.set(i, (counts.get(i) || 0) + 1);
    usageMap.set(sha, counts);
  }
}
function fitScore(r) {
  let inProject = mode === "project",
    base = inProject ? projectBase(P[pid]) : baseFilter;
  if (!base || !r.bases.includes(base)) return 0;
  if (!inProject) return 1;
  let version =
    P[pid].baseVersion ||
    P[pid].baseDirs
      ?.find((x) => lower(x).startsWith(lower(base)))
      ?.match(/[_ -]v?(\d+(?:[._]\d+)+)/i)?.[1]
      .replaceAll("_", ".");
  let fit =
    r.fit?.match(/\d+(?:\.\d+)+/)?.[0] ||
    (category(r) === cats[1] ? r.version : "");
  return version && fit === version ? 2 : 1;
}
const isPaw = (path) =>
  /(?:^|\\)(?:NardoragonTwstPwsMd|Nardo ultimate paws\\VRCFury\\Ultimate Paws)\.prefab$/i.test(
    path,
  );
function pawLink() {
  return link(
    remote("twistpaws").url || "https://jinxxy.com/TwistDGN/ciYIb",
    "TwistDGN · Jinxxy",
  );
}
function catalogueMatch(g){
  const words=normalized(q.value).trim().split(/\s+/).filter(Boolean);
  if(!words.length)return true;
  const ids=g.ids.concat(g.copies||[]);
  const primary=normalized([g.name,g.cat,g.maker,...g.bases,...g.tags,...g.versions,
    ...ids.flatMap(i=>[base(A[i][0]),notes[A[i][0]],record(A[i][0])?.fit])].filter(Boolean).join(" "));
  const tokens=primary.split(/[^\p{L}\p{N}]+/u);
  const extended=normalized(g.key);
  return words.every(w=>tokens.some(t=>t.startsWith(w))||
    (w.length>3&&(primary.includes(w)||extended.includes(w)))||
    (w.length>2 && extended.split(/[^\p{L}\p{N}]+/u).includes(w)));
}
function buildProducts() {
  indexUsage();
  pathIndex = new Map(
    Object.entries(D.quick || {})
      .filter(([, x]) => x[3] == null)
      .map(([k, x]) => [x[0], +k]),
  );

  const kits=new Map(),archives=new Map();
  for (const [path,k,,o] of Object.values(D.quick||{})){
    if(o!=null||k!=="Архив")continue;
    const r=record(path),dir=path.slice(0,-base(path).length-1);
    if(r?.title && lower(base(dir))===lower(r.title) && category(r)===cats[1])kits.set(dir,r);
  }
  let map = new Map();
  for (const [id, [path, k, n, o, t]] of Object.entries(D.quick || {})) {
    let r = record(path);
    if (!["Пакет","Архив"].includes(k) || o != null) continue;
    if (!r?.sha) {
      // Keep newly discovered files searchable before the metadata scan finishes.
      map.set(path, {
        pending: true, name: base(path), key: path, cat: "", ids: [+id],
        bytes: n, time: t, bases: [], tags: [], versions: [], hints: [],
        seen: new Set(), index: map.size,
      });
      continue;
    }
    const kit=kits.get(path.slice(0,-base(path).length-1));
    if(kit && k==="Архив" && r.bases?.some(b=>kit.bases?.includes(b)))r=kit;
    let key = r.title
      ? JSON.stringify([
          category(r),
          r.title.toLowerCase(),
          r.store || r.author || "",
        ])
      : path;
    if(k==="Архив" && r.sha && !kit){
      const fingerprint=r.sha+":"+n;
      if(archives.has(fingerprint)){
        const prior=map.get(archives.get(fingerprint));
        (prior.copies ||= []).push(+id);
        prior.key+=" "+path;
        continue;
      }
      archives.set(fingerprint,key);
    }
    if (!map.has(key))
      map.set(key, {
        name:
          r.title ||
          base(path)
            .replace(/\.(unitypackage|zip|7z|rar|tgz)$/i, "")
            .replace(/^vrmodels_store_/i, "")
            .replace(/[_+]/g, " "),
        cat: category(r),
        ids: [],
        seen: new Set(),
        bases: [],
        time: 0,
        bytes: 0,
        key: "",
        store: r.store,
        ...attribution(r),
        tags: [],
        versions: [],
        index: map.size,
      });
    let g = map.get(key);
    g.ids.push(+id);
    for (let j of P.keys()) if (installState(r.sha, j)) g.seen.add(j);
    g.tags = uniq([...g.tags, ...(r.tags || [])]);
    g.bases = uniq(g.bases.concat(r.bases || []));
    g.time = Math.max(g.time, t);
    if (kit && r===kit) g.kit=true;
    g.bytes += n + (g.ids.length === 1 ? r.extraBytes || 0 : 0);
    g.versions = uniq([...g.versions, r.version]);
    g.key +=
      " " +
      [
        path,
        g.name,
        g.cat,
        r.bases,
        r.version,
        r.fit,
        r.tags,
        g.maker,
        g.market,
        r.evidence,
        r.objects,
        r.author,
        r.description,
        remote(r.store).desc,
        remote(r.store).name,
        r.title === "Just a Slit" ? "JaS Drowsy" : "",
        remote(r.store).url,
      ].join(" ");
  }
  function mergeInstalled(store, ids) {
    const product = [...map.values()].find((g) => g.store === store);
    if (!product) return false;
    for (const id of ids) {
      const owner = D.quick[id][3];
      if (owner != null) product.seen.add(owner);
    }
    return true;
  }
  let paws = Object.keys(D.quick || {})
    .filter((i) => D.quick[i][1] === "Префаб" && isPaw(D.quick[i][0]))
    .map(Number);
  if (paws.length && !mergeInstalled("twistpaws", paws))
    map.set("twistpaws", {
      projectOnly: true,
      name: "NardoPaws",
      store: "twistpaws",
      maker: "TwistDGN",
      market: "Jinxxy",
      key:
        "TwistDGN Twist Customs NardoPaws Ultimate Paws лапы Нардо Nardoragon Jinxxy " +
        paws.map((i) => D.quick[i][0]).join(" "),
      bases: ["Nardoragon"],
      cat: cats[4],
      tags: ["Дополнение"],
      versions: [],
      ids: paws,
      seen: new Set(paws.map((i) => D.quick[i][3])),
      index: map.size,
      bytes: paws.reduce((n, i) => n + D.quick[i][2], 0),
      time: Math.max(...paws.map((i) => D.quick[i][4])),
    });
  let bonk = Object.keys(D.quick || {})
    .filter(
      (i) =>
        D.quick[i][1] === "Префаб" &&
        /\\ZepAssets\\Bonk\\|\\02 - ZepAssets\\Bonk\\/i.test(D.quick[i][0]),
    )
    .map(Number);
  if (bonk.length && !mergeInstalled("bonk", bonk))
    map.set("bonk", {
      projectOnly: true,
      name: "Bonk!",
      store: "bonk",
      maker: "Zepwlert",
      market: "Gumroad",
      key:
        "Bonk! Bonk Basics Supreme Greatness ZepAssets Zepwlert " +
        bonk.map((i) => D.quick[i][0]).join(" "),
      bases: [],
      cat: cats[6],
      tags: ["Эффект"],
      versions: [],
      ids: bonk,
      seen: new Set(bonk.map((i) => D.quick[i][3])),
      index: map.size,
      bytes: bonk.reduce((n, i) => n + D.quick[i][2], 0),
      time: Math.max(...bonk.map((i) => D.quick[i][4])),
    });
  products = [...map.values()];
  for (let g of products) {
    if (g.pending) continue;
    if (g.name.startsWith("Poiyomi"))
      P.forEach((p, i) => {
        if (p.shader?.name === "com.poiyomi." + lower(g.name.split(" ")[1]))
          g.seen.add(i);
        else g.seen.delete(i);
      });
    g.hints = g.bases.length
      ? []
      : uniq([...g.seen].map((i) => projectBase(P[i])));
    g.key += " " + g.hints.join(" ");
    g.versions.sort((a, b) => coll.compare(b, a));
    if (g.projectOnly) {
      const meta = corrections["embedded:" + g.store] || {};
      g.name = meta.title || g.name;
      g.tags = meta.tags || g.tags;
      g.key += " " + g.name + " " + g.tags.join(" ");
      continue;
    }
    g.ids.sort((a, b) => {
      let r = record(D.quick[a][0]),
        s = record(D.quick[b][0]);
      return (
        coll.compare(r.fit || "", s.fit || "") ||
        coll.compare(s.version || "", r.version || "")
      );
    });
  }
}
function snapshotFilters() {
  return {
    maker,
    presence,
    market,
    baseFilter,
    tagFilter,
    catFilter,
    onlyFav,
    onlyNew,
    scope,
  };
}
function restoreFilters(state) {
  ({
    maker,
    presence,
    market,
    baseFilter,
    tagFilter,
    catFilter,
    onlyFav,
    onlyNew,
    scope,
  } = state);
}
function goBack() {
  mode = back;
  q.value = previous.query || "";
  page = previous.page || 0;
  assetKind = previous.assetKind || "Библиотека";
  dup = !!previous.dup;
  if (previous.filters) restoreFilters(previous.filters);
  render();
  v.scrollTop = previous.scroll || 0;
}
function viewKey() {
  return "layout-" + (mode === "fav" ? "projects" : mode);
}
function views() {
  layout = localStorage[viewKey()] || "list";
  return (
    '<div class="switch">' +
    ["list", "grid"]
      .map(
        (k, j) =>
          `<button aria-pressed="${layout === k}" title="${j ? "Сетка" : "Список"}" aria-label="${j ? "Сетка" : "Список"}" onclick="localStorage[viewKey()]='${k}';page=0;render()">${icon(k)}</button>`,
      )
      .join("") +
    "</div>"
  );
}
const direction = (key) => (localStorage["reverse-" + key] === "1" ? -1 : 1);
function changeOrder(key, field, active) {
  localStorage["reverse-" + key] = active && direction(key) === 1 ? "1" : "0";
  switch (key) {
    case "assetSort":
      assetSort = localStorage.assetSort = field;
      break;
    case "modelSort":
      modelSort = localStorage.modelSort = field;
      break;
    case "projectSort":
      sort = localStorage.projectSort = field;
      break;
    case "favOrder":
      localStorage.favOrder = field;
      break;
    case "disk":
      disk.order = localStorage.diskOrder = field;
      break;
    case "backupSort":
      localStorage.backupSort = field;
      break;
  }
  if (key !== "favOrder") page = 0;
  render(true);
}
function order(key, val) {
  const fields = [
    ["name", "Название"],
    ["size", "Размер"],
    ["date", "Дата"],
  ];
  if (key === "projectSort" || key === "backupSort")
    fields.push(["opened", "Открытие"]);
  return (
    '<div class="sortKeys" role="group" aria-label="Сортировка">' +
    fields
      .map(([field, label]) => {
        const active = field === val,
          up = (field === "name" ? 1 : -1) * (active ? direction(key) : 1) > 0;
        const name =
          field === "date"
            ? key === "backupSort"
              ? "Дата бекапа"
              : "Дата изменения"
            : field === "opened"
              ? "Последнее открытие"
              : label;
        const state = active
          ? up
            ? "по возрастанию"
            : "по убыванию"
          : "сортировать";
        const glyph = active
          ? icon(up ? "up" : "down", 16)
          : '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M5 6l3-3 3 3M5 10l3 3 3-3"/></svg>';
        return `<button type="button" aria-pressed="${active}" aria-label="${name} · ${state}" title="${name} · ${state}${active ? " · нажми для смены порядка" : ""}" onclick="changeOrder('${key}','${field}',${active})">${label}${glyph}</button>`;
      })
      .join("") +
    "</div>"
  );
}
function showCards(
  list,
  card,
  paginate = true,
  forceRows = false,
  sorting = "",
) {
  let limit = paginate
    ? layout === "grid"
      ? 24
      : 36
    : Math.max(list.length, 1);
  if (paginate)
    page = Math.min(page, Math.max(0, Math.ceil(list.length / limit) - 1));
  let from = paginate ? page * limit : 0,
    bar = paginate ? pager(list.length, limit) : "";
  return list.length
    ? (sorting ? `<div class="resultTools">${sorting}${bar}</div>` : bar) +
        `<div class="shelf ${!forceRows && layout === "grid" ? "grid" : "rows"}">` +
        list
          .slice(from, from + limit)
          .map(card)
          .join("") +
        "</div>" +
        bar
    : collectionEmpty();
}

function collectionEmpty() {
  const panel = (glyph, heading, hint, action) =>
    `<div class="collectionEmpty">${icon(glyph, 32)}<h2>${heading}</h2><p>${hint}</p>${action}</div>`;
  if (q.value.trim())
    return panel("search", "Ничего не найдено", "Попробуйте другое название или очистите поиск.",
      btn("Очистить поиск", "q.value='';page=0;render();q.focus()", "close", "add"));
  if (mode === "fav")
    return panel("star", "В избранном пока пусто", "Нажмите звезду рядом с проектом или ассетом, чтобы добавить его сюда.",
      btn("К проектам", "nav('projects')", "grid", "add"));
  if (mode === "projects" || mode === "copies")
    return P.length
      ? panel("grid", "В этой группе нет проектов", "Проверьте другие группы, включая архив.",
          btn("Все проекты", "filter='Все';page=0;render()", "grid", "add"))
      : panel("folder", "Проекты пока не добавлены",
          mode === "copies" ? "Добавьте проект, чтобы сохранить его первую версию." : "Подключите папку с проектами Unity или найдите их на дисках.",
          btn("Подключить проекты", "settings()", "folder", "add"));
  if (mode === "avatars" && published)
    return panel("user", "Нет аватаров VRChat", "Здесь появятся аватары из проектов. Показ примеров можно включить в настройках.",
      btn("Настройки показа", "settings('catalog')", "gear", "add"));
  if (mode === "avatars" || mode === "assets" || (mode === "project" && tab === 5)) {
    if (!products.length || mode === "avatars")
      return panel("box", mode === "avatars" ? "Моделей пока нет" : "Библиотека ассетов пуста",
        "Добавьте пакет Unity или архив с пакетом.",
        btn("Добавить в библиотеку", "inboxDialog()", "plus", "add"));
    return panel("search", "Нет подходящих ассетов", "Попробуйте убрать ограничения по модели или категории.",
      btn("Показать все ассеты", "resetFilters();baseFilter='';render()", "grid", "add"));
  }
  return empty();
}

function btn(label, action, glyph = "", cls = "", compact = false) {
  return `<button type="button" class="${cls}" aria-label="${esc(label)}" title="${esc(label)}" onclick="event.stopPropagation();${esc(action)}">${glyph ? icon(glyph, 17) : ""}${compact ? "" : esc(label)}</button>`;
}
const starBtn = (active, action) =>
  btn(
    active ? "Убрать из избранного" : "В избранное",
    action,
    "star",
    active ? "fav" : "",
    true,
  );
function item(
  name,
  img,
  glyph,
  tag,
  sub,
  meta,
  buttons,
  action,
  hint = "",
  stamp = "",
) {
  return `<article class="entry" tabindex="0" role="button" title="${esc(hint || name)}" onkeydown="if(event.target===this&&event.key==='Enter')this.click()" onclick="${action}"><div class="poster">${icon(glyph, 29)}${img ? `<img loading="lazy" src="${esc(img)}" onerror="this.remove()">` : ""}</div><div class="caption"><div class="over cut">${stamp}${icon(glyph, 14)}${esc(tag)}</div><h3 class="cut">${esc(name)}</h3><p class="cut">${esc(sub)}</p></div><div class="metrics">${meta}</div><div class="actions">${buttons}</div></article>`;
}
function projectCard(i) {
  let p = P[i],
    b = projectBase(p),
    frames = projectFrames(i);
  return item(
    p.name,
    frames[0].img,
    p.world ? "layers" : "user",
    (p.open ? "● В Unity · " : "") +
      (b || (p.world ? "Мир" : p.path.split("\\").at(-2))),
    [frames[0].name, "Unity " + p.version].filter(Boolean).join(" · "),
    `<b>${size(p.bytes)}</b><p>${p.opened ? (p.estimate ? "≈ " : "") + date(p.opened) : ""}</p><p>${p.prefabs} преф. · ${packageIds(p).length} пак.</p>`,
    btn("Управление пакетами", "openProject(" + i + ",2)", "gear", "", true) +
      starBtn(favorites.includes(p.path), "favorite(" + i + ")") +
      btn("Папка проекта", "api('folder/" + i + "')", "folder", "", true),
    "openProject(" + i + ")",
    p.path,
  )
    .replace(
      '<article class="entry"',
      `<article data-project="${i}" class="entry ${p.open ? "liveCard" : ""}"`,
    )
    .replace(
      '<div class="poster">',
      `<div class="poster">${frames.length > 1 ? '<button class="frameCount" title="Следующий аватар" onclick="event.stopPropagation();rotateCard(this.closest(\'article\'),1)">1 / ' + frames.length + "</button>" : ""}`,
    );
}
function file(i) {
  let [path, k, n, o] = A[i];
  return item(
    base(path),
    assetImg(i),
    fileGlyph(path),
    k,
    notes[path] ||
      path
        .slice(0, path.lastIndexOf("\\"))
        .replace(/^.*?\\Assets\\/i, "Assets / "),
    size(n),
    starBtn(starred.includes(path), "toggleStar(" + i + ")") +
      (dup
        ? btn("Сравнить", "compareGroup(" + i + ")")
        : k === "Пакет" && o == null
          ? btn("Добавить в проект", "choose(" + i + ")", "plus")
          : btn(
              "Показать в папке",
              "api('show/" + i + "')",
              "folder",
              "",
              true,
            )),
    "details(" + i + ")",
    path,
  );
}
function groupStar(index) {
  let g = products[index],
    paths = g.ids.concat(g.copies||[]).map((i) => A[i][0]);
  starred = isStar(g)
    ? starred.filter((x) => !paths.includes(x))
    : starred.concat(paths);
  localStorage.starred = JSON.stringify(starred);
  render(true);
}
const glyphFor = (c) =>
  [
    "box",
    "user",
    "shirt",
    "hair",
    "tag",
    "layers",
    "wand",
    "user",
    "tool",
    "layers",
    "image",
    "box",
  ][cats.indexOf(c)] || "box";
function groupImg(g) {
  if (g.projectOnly) return assetImg(g.ids[0]);
  return (
    g.ids.map((i) => localStorage["cover:" + A[i][0]]).find(Boolean) ||
    [...g.ids]
      .sort((a, b) => fitScore(info(b)) - fitScore(info(a)))
      .map((i) => preview(remote(info(i).store).pic))
      .find(Boolean) ||
    g.ids.map(assetImg).find(Boolean)
  );
}
function productCard(g) {
  if (g.pending) {
    const status = readingMetadata ? "Читаю сведения…" : "Нет сведений";
    return `<article class="entry pendingFile" title="${esc(g.key)}">
      <div class="poster">${icon("box", 29)}</div>
      <div class="caption"><div class="over cut">${status}</div>
        <h3 class="cut">${esc(g.name)}</h3><p class="cut">${esc(g.key)}</p>
      </div><div class="metrics">${size(g.bytes)}</div></article>`;
  }
  const damaged = !g.projectOnly && g.ids.every((i) => info(i).broken);
  const states = new Map();
  if (!g.projectOnly)
    for (const id of g.ids) {
      const sha = info(id).sha;
      for (const j of mode === "project" ? [pid] : P.keys()) {
        const state = installState(sha, j);
        if (
          state &&
          (!states.has(j) || state === "full" || states.get(j) === "pending")
        )
          states.set(j, state);
      }
    }
  const full = [...states].filter(([, state]) => state === "full");
  const stamp = "";
  let version = g.versions[0],
    update = newer(remote(g.store).version, version);
  return item(
    g.name,
    groupImg(g),
    glyphFor(g.cat),
    [
      g.cat,
      ...new Set(g.ids.map(i=>formatName(A[i][0]))),
      g.ids.some(j=>info(j).missingVolume) ? "Неполный архив" : damaged && "Повреждён",
      !stamp && mode === "project" && g.seen.has(pid)
        ? g.name.startsWith("Poiyomi")
          ? "В проекте " + P[pid].shader.version
          : "Найдены префабы"
        : false,
      !g.bases.length && [5, 6, 8, 9].includes(cats.indexOf(g.cat))
        ? "Общее"
        : false,
      version && "v" + version.replace(/^v/i, ""),
      g.projectOnly
        ? "Только в проекте"
        : g.ids.length > 1 && g.ids.length + (g.kit?" арх.":" вар."),
      update
        ? "Обновление"
        : Date.now() / 1000 - g.time < 1209600
          ? "Новое"
          : "",
    ]
      .filter(Boolean)
      .join(" · "),
    [
      g.maker,
      g.hints.length ? g.hints.join(", ") : "",
      g.bases.join(" · "),
      ...g.tags.map((x) => "#" + x),
    ]
      .filter(Boolean)
      .join(" · ") ||
      (g.ids.some(i=>A[i][1]==="Архив") ? "Архив" : "Unity Package"),
    `<b>${size(g.bytes)}</b><p>${date(g.time).split(",")[0]}</p>`,
    starBtn(isStar(g), "groupStar(" + g.index + ")") +
      (!g.projectOnly && g.ids.every(i=>A[i][1]!=="Пакет") ? btn("Комплект","variants("+g.index+")","folder") : damaged
        ? btn("Что случилось", "details(" + g.ids[0] + ")")
        : g.projectOnly
          ? btn("Префабы", "variants(" + g.index + ")", "folder")
          : btn(
              mode === "project" && full.length
                ? "Управление"
                : "Добавить в проект",
              g.ids.length === 1
                ? "choose(" + g.ids[0] + ")"
                : "variants(" + g.index + ")",
              "plus",
              "add",
            )),
    "variants(" + g.index + ")",
    A[g.ids[0]][0],
    stamp,
  );
}
function evidencePanel(r) {
  let section = (name, arr) =>
    arr?.length
      ? `<details><summary>${name} · ${arr.length}</summary>${arr.map((x) => "<p>" + esc(x) + "</p>").join("")}</details>`
      : "";
  return (
    section(
      "В комплекте" + (r.extraBytes ? " · " + size(r.extraBytes) : ""),
      r.extras,
    ) + section("Найдено в пакете", r.evidence)
  );
}
function projectFilesList(g) {
  return `<h3>В проектах · ${g.seen.size}</h3>${g.ids.map((i) => `<div class="line"><div class="space cut"><b>${esc(P[A[i][3]]?.name || "")}</b><p class="cut" title="${esc(A[i][0])}">${esc(base(A[i][0]))}</p></div>${btn("Показать в папке", "api('show/" + i + "')", "folder", "", true)}${btn("Префабы", "m.close();openProject(" + A[i][3] + ",1)", "box")}</div>`).join("")}`;
}
function variants(index) {
  if (products[index].projectOnly) return details(products[index].ids[0]);
  const ids = [...products[index].ids];
  details(ids.sort((a,b)=>Number(info(b).title===products[index].name)-Number(info(a).title===products[index].name)||fitScore(info(b))-fitScore(info(a)))[0]);
}
function modelPanel(p) {
  let b = projectBase(p);
  if (!b) return "";
  let g = products.find((x) => isModel(x) && x.name === b),
    dir = p.dragon || p.baseDirs?.find((x) => lower(x).startsWith(lower(b))),
    version =
      p.baseVersion ||
      dir?.match(/[_ -]v?(\d+(?:[._]\d+)+)/i)?.[1].replaceAll("_", "."),
    s = remote(lower(b)),
    img = (g && groupImg(g)) || preview(s.pic);
  return `<div class="panel row model">${img ? '<div class="thumb big"><img src="' + esc(img) + '"></div>' : ""}<div class="space"><div class="over">Базовая модель</div><h3>${esc(b)} ${esc(version || "")}</h3><p>${esc(dir ? "Assets/" + dir : "По пути проекта")}${g ? " · Локально " + esc(g.versions.join(", ")) : ""}</p></div>${g ? btn("В библиотеке", "variants(" + g.index + ")", "box", "add") : ""}${g ? btn("Показать пакет", "api('show/" + (g.ids.find((i) => info(i).version === version) ?? g.ids[0]) + "')", "folder") : ""}${link(s.url, "У автора")}</div>`;
}

function ordered(list, key, group = "assetSort") {
  const dir = direction(group);
  return list.sort(
    (a, b) =>
      dir *
      (key === "size"
        ? b.bytes - a.bytes
        : key === "date"
          ? b.time - a.time
          : coll.compare(a.name, b.name)),
  );
}

let maker = "",
  market = "",
  tagFilter = "",
  pkgSource = "",
  corrections = JSON.parse(localStorage.corrections || "{}");
const knownSources = [
  "Gumroad",
  "Jinxxy",
  "Локальные",
  "На проверку",
  "Без страницы",
  "Unity Asset Store",
  "Poiyomi",
  "Fara",
  "BOOTH",
  "GitHub",
];
function attribution(r) {
  let url = remote(r.store).url || r.page || "",
    m = url.match(/^https:\/\/([\w-]+)\.gumroad\.com\//i),
    j = url.match(/^https:\/\/jinxxy\.com\/([^/]+)/i);
  return {
    market: url.includes("assetstore.unity.com")
      ? "Unity Asset Store"
      : url.includes("poiyomi.com")
        ? "Poiyomi"
        : url.includes("modularmember.wzyss.dev")
          ? "Fara"
          : url.includes("booth.pm")
            ? "BOOTH"
            : url.includes("github.com")
              ? "GitHub"
              : knownSources[m ? 0 : j ? 1 : 2],
    maker: r.author || m?.[1] || j?.[1] || "",
  };
}
function record(path) {
  let r = X.catalog[path];
  if (!r || !corrections[r.sha]) return r;
  let meta = { ...r, ...corrections[r.sha] };
  if (meta.manualUrl) {
    meta.store = "custom-" + r.sha;
    X.public[meta.store] = { url: meta.manualUrl, name: meta.title };
  }
  return meta;
}
function editMeta(i) {
  let r = info(i);
  dialog(
    "Сведения об ассете",
    `<p>Правка сохранится локально для этого файла. Одинаковое название в одной категории объединяет варианты.</p><div class="fields">
 <label>Название<input id="mt" maxlength="120" value="${esc(r.title || pretty(i))}"></label>
 <label>Страница автора<input type="url" id="mu" maxlength="400" placeholder="https://…" value="${esc(r.manualUrl || "")}"></label>
 <label>Категория<select id="mc">${options(cats.slice(1), category(r))}</select></label>
 <label>Модели через запятую<input id="mb" maxlength="250" value="${esc(r.bases.join(", "))}"></label>
 <label>Версия<input id="mv" maxlength="40" value="${esc(r.version)}"></label>
 <label>Теги через запятую<input id="mg" maxlength="240" value="${esc((r.tags || []).join(", "))}"></label>
 </div><div class="tools">${btn("Сохранить", "saveMeta(" + i + ")", "", "primary")}${btn("Вернуть определение", "saveMeta(" + i + ",true)")}${btn("Отмена", "details(" + i + ")")}</div>`,
  );
}
function saveMeta(i, reset = false) {
  let r = info(i),
    csv = (id) =>
      uniq(
        $(id)
          .value.split(",")
          .map((x) => x.trim()),
      );
  let custom = $("mu").value.trim();
  if (
    !reset &&
    custom &&
    !/^https:\/\/(?:(?:[\w-]+\.)?gumroad\.com|jinxxy\.com|(?:[\w-]+\.)?booth\.pm|github\.com|boosty\.to|www\.patreon\.com|assetstore\.unity\.com)\/[a-zA-Z0-9._/-]+$/.test(
      custom,
    )
  )
    return toast("Нужна HTTPS-ссылка на страницу товара без параметров");
  if (reset) delete corrections[r.sha];
  else
    corrections[r.sha] = {
      ...corrections[r.sha],
      manualUrl: custom,
      title: $("mt").value.trim(),
      version: $("mv").value.trim(),
      category: String($("mc").selectedIndex + 1).padStart(2, "0"),
      bases: csv("mb"),
      tags: csv("mg"),
    };
  localStorage.corrections = JSON.stringify(corrections);
  buildProducts();
  render(true);
  details(i);
}
function resetFilters() {
  q.value = presence = maker = market = tagFilter = catFilter = baseFilter = "";
  onlyFav = onlyNew = dup = false;
  page = 0;
  if (mode === "project" && tab === 5) baseFilter = projectBase(P[pid]);
}
let assetFiltersOpen = false;
function assets() {
  const projectMode = mode === "project";
  if (!projectMode && assetKind !== "Библиотека") return rawAssets();
  let filtered = products.filter(
    (g) =>
      (!onlyFav || isStar(g)) &&
      (!onlyNew || g.ids.some(recent)) &&
      (!baseFilter ||
        g.bases.includes(baseFilter) ||
        g.hints.includes(baseFilter) ||
        (projectMode &&
          (g.seen.has(pid) ||
            (!g.bases.length &&
              [5, 6, 8, 9].includes(cats.indexOf(g.cat)))))) &&
      (!presence ||
        (presence === "Есть совпадения"
          ? projectMode
            ? g.seen.has(pid)
            : g.seen.size
          : !(projectMode ? g.seen.has(pid) : g.seen.size))) &&
      (!maker || maker === g.maker) &&
      (!market ||
        market === g.market ||
        (market === "Без страницы" && !g.store) ||
        (market === "На проверку" &&
          g.ids.some(
            (i) =>
              !info(i).reviewed &&
              !info(i).store &&
              X.matches?.[info(i).sha]?.items?.length,
          ))) &&
      (!tagFilter || g.tags.includes(tagFilter)) &&
      catalogueMatch(g),
  );
  let list = ordered(
    filtered.filter((g) => !catFilter || g.cat === catFilter),
    assetSort,
  );
  if (projectMode)
    list.sort((a, b) => Number(b.seen.has(pid)) - Number(a.seen.has(pid)));
  let labels = uniq(products.flatMap((g) => g.tags)).sort(),
    count = (c) => filtered.filter((g) => !c || g.cat === c).length;
  let summary = `${list.length} из ${products.length} · ${list.reduce((t, g) => t + (g.projectOnly ? 0 : g.ids.length), 0)} пакетов · ${size(list.reduce((t, g) => t + g.bytes, 0))}`;
  const filterCount = [market, maker, presence, tagFilter].filter(
    Boolean,
  ).length;
  let tools = `<div class="tools">${selector(uniq([...products.flatMap((g) => [...g.bases, ...g.hints]), baseFilter]).sort(), baseFilter, "baseFilter", "Все модели")}${flag("assetFiltersOpen", assetFiltersOpen, "Фильтры" + (filterCount ? " · " + filterCount : ""))}${assetFiltersOpen ? ` ${selector(knownSources, market, "market", "Все источники")}${selector(uniq(products.map((g) => g.maker)).sort(), maker, "maker", "Все авторы")}${selector(["Есть совпадения", "Без совпадений"], presence, "presence", "Все ассеты")}${labels.length ? selector(labels, tagFilter, "tagFilter", "Все теги") : ""}` : ""}<div class="space"></div>${btn("Сбросить", "resetFilters();render()", "sync")}`;
  let categories = `<div class="categories">${cats
    .filter((c) => !c || c === catFilter || count(c))
    .map((c) =>
      btn(
        (c || "Все") + " · " + count(c),
        "catFilter=cats[" + cats.indexOf(c) + "];page=0;render()",
        c ? glyphFor(c) : "grid",
        c === catFilter ? "on" : "",
      ),
    )
    .join("")}</div>`;
  let actions = `${flag("onlyFav", onlyFav, icon("star", 15) + "Избранные") + flag("onlyNew", onlyNew, icon("clock", 15) + "За 14 дней")}<div class="space"></div>${views()}</div>`;
  let head = projectMode
    ? "<p>" +
      summary +
      " · Сначала совпадения в проекте, затем ассеты для модели и общие инструменты.</p>"
    : `<div class="row"><div class="space">${title("Ассеты", summary)}</div>${btn("Добавить в библиотеку", "inboxDialog()", "plus", "primary") + btn("Файлы и дубли", "scope='all';resetFilters();assetKind='Все типы';render()", "folder") + btn("Организовать", "sortLibrary()", "layers")}</div>`;
  if (!products.length && !projectMode && !q.value.trim())
    return title("Ассеты", "Пакеты и архивы Unity") + collectionEmpty();
  return (
    head +
    tools +
    actions +
    categories +
    showCards(list, productCard, true, false, order("assetSort", assetSort))
  );
}
function avatarList() {
  let pub = new Map();
  P.forEach((p, i) =>
    p.avatars.forEach((a, j) => {
      if (!visibleAvatar(a)) return;
      let row = pub.get(a.id) || {
        id: a.id,
        name: a.name || a.id,
        bytes: 0,
        time: 0,
        refs: [],
        img: "",
      };
      row.img ||= imageUrl(i, j);
      row.refs.push([i, j]);
      row.bytes += p.bytes;
      row.time = Math.max(row.time, p.newest || 0);
      pub.set(a.id, row);
    }),
  );
  let models = products.filter(isModel),
    list = published
      ? [...pub.values()].filter((r) =>
          match([r.name, r.id, ...r.refs.map(([i]) => P[i].path)].join(" ")),
        )
      : models.filter(catalogueMatch);
  return (
    title(
      "Аватары",
      published
        ? "Аватары из проектов · показ примеров можно изменить в настройках"
        : "Модели из локальных пакетов · версии и исходные файлы",
    ) +
    `<div class="tools">${btn("Модели · " + models.length, "published=false;page=0;render()", "box", published ? "" : "on")}${btn("VRChat · " + pub.size, "published=true;page=0;render()", "user", published ? "on" : "")}<div class="space"></div>${order("modelSort", modelSort)}${views()}</div>` +
    showCards(
      ordered(list, modelSort, "modelSort"),
      published
        ? (r) =>
            item(
              r.name,
              r.img,
              "user",
              "VRChat",
              r.refs.map(([i]) => P[i].name).join(" · "),
              size(r.bytes),
              link("https://vrchat.com/home/avatar/" + r.id, "VRChat"),
              "publication(" + r.refs[0].join(",") + ")",
              r.id,
            )
        : productCard,
    )
  );
}
function publication(i, j) {
  let a = P[i].avatars[j];
  dialog(
    a.name || a.id,
    avatarRow(i, j) +
      "<h3>Проекты</h3>" +
      P.map((p, n) =>
        p.avatars.some((x) => x.id === a.id)
          ? `<div class="line"><div class="space">${esc(p.name)}<p>${esc(p.path)}</p></div>${size(p.bytes)}${btn("Открыть", "m.close();openProject(" + n + ")", "folder")}</div>`
          : "",
      ).join(""),
  );
}
const packageIds = (p) =>
  Object.keys(p.packages).filter((k) => !k.startsWith("com.unity."));
function addRepo() {
  dialog(
    "Добавить репозиторий VPM",
    '<p>Публичная ссылка на индекс пакетов</p><input id="repoUrl" placeholder="https://…" style="width:100%"><div class="tools">' +
      btn("Продолжить", "submitRepo()", "plus", "primary") +
      '</div><p id="repoError"></p>',
  );
}
function submitRepo() {
  try {
    let url = new URL($("repoUrl").value.trim());
    if (
      url.protocol !== "https:" ||
      url.password ||
      url.username ||
      url.search ||
      url.hash
    )
      throw Error();
    let hex = [...new TextEncoder().encode(url.href)]
      .map((b) => b.toString(16).padStart(2, "0"))
      .join("");
    confirmJob(
      "repoadd/" + hex,
      "Добавить источник в VPM?",
      url.href + " · Устанавливай пакеты только от доверенных авторов.",
    );
  } catch {
    $("repoError").textContent = "Нужна HTTPS-ссылка без пароля и параметров.";
  }
}
function managedPackage(p, k) {
  const state = p.vpm?.[k];
  return (
    !p.packages[k] ||
    !!(
      state?.source === "VPM" &&
      state.actual &&
      (!state.locked || state.locked === state.actual)
    )
  );
}
function packageUI(p, i) {
  let installed = packageIds(p),
    free = Object.keys(repo).filter(
      (k) =>
        !p.packages[k] &&
        !k.startsWith("com.unity.") &&
        repo[k].versions?.length,
    ),
    best = (k) =>
      !managedPackage(p, k)
        ? null
        : beta
          ? repo[k]?.versions[0]
          : repo[k]?.version,
    updates = installed.filter((k) => {
      let vs = repo[k]?.versions || [],
        pos = vs.indexOf(p.packages[k]);
      return (
        best(k) &&
        (pos < 0 ? newer(best(k), p.packages[k]) : vs.indexOf(best(k)) < pos)
      );
    }),
    rec = free.filter(
      (k) =>
        /^(com\.vrcfury\.vrcfury|nadena\.dev\.(modular-avatar|ndmf)|com\.anatawa12\.avatar-optimizer|com\.github\.kurotu\.vrc-quest-tools|com\.vrchat\.base)$/.test(
          k,
        ) &&
        (!p.world || k === "com.vrchat.base"),
    ),
    sets = [
      installed,
      updates,
      free,
      rec,
      uniq([...installed, ...free]),
      Object.keys(p.packages).filter((k) => k.startsWith("com.unity.")),
    ],
    keys = sets[pkgTab]
      .filter(
        (k) =>
          (pkgTab === 5 || !pkgSource || repo[k]?.repo === pkgSource) &&
          match([k, repo[k]?.name, repo[k]?.repo, repo[k]?.desc].join(" ")),
      )
      .sort(
        (a, b) =>
          Number(updates.includes(b)) - Number(updates.includes(a)) ||
          coll.compare(repo[a]?.name || a, repo[b]?.name || b),
      );
  return (
    packageToolbar(sets, i) +
    (pkgTab === 5
      ? "<p>Встроенные пакеты Unity · управляются редактором</p>"
      : batchBar(keys, best)) +
    showCards(
      keys,
      (k) => {
        if (pkgTab === 5)
          return `<div class="line pkg">${icon("box")}<span class="space">${esc(k)}</span><span class="pill">${esc(p.packages[k])}</span></div>`;
        const st = p.vpm?.[k];
        if (st?.source === "VPM" && !managedPackage(p, k))
          return `<div class="line pkg">${picker(k)}<div class="space"><b>${esc(repo[k]?.name || k)}</b><p>Нужна версия ${esc(st.locked || st.dependencies || "из проекта")} · ${st.actual ? "на диске " + esc(st.actual) : "нет файлов"}</p></div>${btn("Исправить пакеты", "vpmAction(" + i + ",'resolve','')", "sync", "add")}</div>`;
        let r = !managedPackage(p, k) ? {} : repo[k] || {},
          old = p.packages[k],
          target =
            queue.get(k) ||
            (old && !updates.includes(k) && best(k) ? old : best(k)),
          vs = r.versions || [],
          update = updates.includes(k),
          versions = uniq([
            target,
            old,
            ...vs.filter((v) => !v.includes("-")).slice(0, 80),
            ...(beta ? vs.filter((v) => v.includes("-")).slice(0, 40) : []),
          ]);
        let action = (op) =>
          "vpmAction(" +
          i +
          "," +
          JSON.stringify(op) +
          "," +
          JSON.stringify(k) +
          ")";
        return `<div class="line pkg">${picker(k, target)}<div class="space"><b>${esc(r.name || k)}</b> ${old ? '<span class="pill">' + esc(old) + "</span>" : ""} ${update ? '<span class="accent"> → ' + esc(target) + "</span>" : ""}<p title="${esc(r.desc || "")}">${esc([r.name ? k : "", r.repo].filter(Boolean).join(" · "))} ${r.changes?.startsWith("https://github.com/") ? link(r.changes.split(/[?#]/)[0], "Изменения") : ""}</p></div><div class="pkgActions">${target ? `<select aria-label="Версия" id="ver-${esc(k)}" data-key="${esc(k)}" onchange="packageVersion(this)" data-old="${esc(old || "")}">${options(versions, target)}</select>` + btn(old ? (update ? "Обновить" : "Установлен") : "Установить", action(old ? "upgrade" : "install"), "", "add packageApply").replace("<button", old === target ? "<button disabled" : "<button") : ""}${!r.versions && old ? '<small class="localPkg" title="Пакета нет в подключённых источниках VCC">Только в проекте</small>' : ""}${!target && r.versions?.length ? btn("Включить бета-версии", "setBeta(true)") : ""}${old && r.versions && k !== "com.vrchat.core.vpm-resolver" ? btn("Удалить пакет", action("remove"), "trash", "", true) : ""}</div></div>`;
      },
      true,
      true,
    )
  );
}
