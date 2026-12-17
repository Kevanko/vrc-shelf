let queue = new Map(),
  selectable = [],
  linkedStores = JSON.parse(localStorage.linkedStores || "{}"),
  disposeViewer = null;
function eligible(k, version) {
  if (!managedPackage(P[pid], k)) return false;
  let old = P[pid].packages[k],
    vs = repo[k]?.versions || [];
  return (
    !!version &&
    (!old ||
      (vs.includes(old)
        ? vs.indexOf(version) < vs.indexOf(old)
        : newer(version, old)))
  );
}
const packageSelection = new Set();
function batchBar(keys, best) {
  selectable = keys;
  const all = keys.length && keys.every((k) => packageSelection.has(k));
  return `<div class="row batch"><label><input type="checkbox" ${all ? "checked" : ""} onchange="selectAllPackages(this.checked)"> Все на вкладке · ${keys.length}</label>${packageSelection.size ? btn("Снять выбор", "packageSelection.clear();queue.clear();render(true)") : ""}<span class="space"></span><small>${packageSelection.size ? "Выбрано " + packageSelection.size + " · без изменений " + (packageSelection.size - queue.size) : "Можно установить или обновить · " + keys.filter((k) => eligible(k, best(k))).length}</small>${queue.size ? btn("Применить изменения · " + queue.size, "reviewBatch()", "box", "primary") : ""}</div>`;
}
function selectPackage(k, on, ver) {
  if (on) packageSelection.add(k);
  else packageSelection.delete(k);
  if (on && eligible(k, ver)) queue.set(k, ver);
  else queue.delete(k);
}
function selectAllPackages(on) {
  for (let k of selectable)
    selectPackage(
      k,
      on,
      $("ver-" + k)?.value ||
        (beta ? repo[k]?.versions?.[0] : repo[k]?.version),
    );
  render(true);
}
function changePackage(el, select) {
  const k = el.dataset.key;
  selectPackage(k, select, $("ver-" + k)?.value);
  render(true);
}
function packageVersion(el) {
  const k = el.dataset.key,
    b = el.nextElementSibling;
  b.disabled = el.value === el.dataset.old;
  b.textContent = b.disabled
    ? "Установлен"
    : !el.dataset.old
      ? "Установить"
      : eligible(k, el.value)
        ? "Обновить"
        : "Откатить";
  b.title = b.textContent;
  b.setAttribute("aria-label", b.title);
  if (packageSelection.has(k)) {
    selectPackage(k, true, el.value);
    const bar = document.querySelector(".batch");
    if (bar)
      bar.outerHTML = batchBar(selectable, (k) =>
        beta ? repo[k]?.versions?.[0] : repo[k]?.version,
      );
  }
}
function picker(k) {
  return `<input class="mark" type="checkbox" aria-label="Выбрать ${esc(k)}" data-key="${esc(k)}" onchange="changePackage(this,this.checked)" ${packageSelection.has(k) ? "checked" : ""}>`;
}
function packagePlan(project, selected) {
  const conflicts = [],
    deps = new Set();
  const unity = (v) => {
    const m = /^(\d+)\.(\d+)/.exec(v);
    return m ? Number(m[1]) * 10000 + Number(m[2]) : null;
  };
  for (const [k, ver] of selected) {
    const meta = repo[k]?.byVersion?.[ver];
    if (!meta) continue;
    if (unity(project.version) && unity(project.version) < unity(meta.unity))
      conflicts.push(k + " требует Unity " + meta.unity + " или новее");
    for (const [dep, range] of Object.entries(meta.requires || {})) {
      const target = selected.get(dep);
      if (!target) {
        if (!project.vpm?.[dep]?.actual) deps.add(dep + " " + range);
      } else if (
        /^>=\s*\d+\.\d+\.\d+$/.test(range) &&
        newer(range.slice(2).trim(), target)
      ) {
        conflicts.push(
          k + " требует " + dep + " " + range + " · выбрано " + target,
        );
      }
    }
  }
  return { conflicts, deps: [...deps] };
}
function reviewBatch() {
  if (!queue.size || busy) return;
  if (queue.size > 100) return toast("Выбери до 100 пакетов за один раз");
  const plan = [...queue]
    .map(([k, v]) =>
      [P[pid].packages[k] ? "upgrade" : "install", k, v].join("~"),
    )
    .join(",");
  reviewPackages(pid, plan);
}
let currentReview;
async function reviewPackages(i, plan) {
  const review = { i, plan, when: D.when };
  currentReview = review;
  const title = "Изменения · " + P[i].name;
  dialog(
    title,
    '<p id="resolving">Проверяю зависимости в отдельной папке. Недостающие пакеты загружаются в кеш VPM.</p>',
  );
  try {
    const result = await api("vpmpreview/" + i + "/0/" + plan);
    if (currentReview !== review || !m.open || !$("resolving")) return;
    const requested = new Map(
      plan
        .split(",")
        .map((x) => x.split("~"))
        .filter((x) => x[2])
        .map((x) => x.slice(1)),
    );
    const problems = [
      ...new Set([
        ...result.conflicts,
        ...packagePlan(P[i], requested).conflicts,
      ]),
    ];
    const groups = new Map();
    for (const x of result.changes) {
      const label = !x.new
        ? "Будут удалены"
        : !x.old
          ? "Будут установлены"
          : "Смена версии";
      if (!groups.has(label)) groups.set(label, []);
      groups.get(label).push(x);
    }
    let html = problems.length
      ? "<h3>Что мешает применить изменения</h3>" +
        problems.map((x) => "<p>" + esc(x) + "</p>").join("")
      : "";
    for (const [label, rows] of groups) {
      html += "<h3>" + label + " · " + rows.length + "</h3>";
      for (const x of rows) {
        const source = repo[x.id]?.byVersion?.[x.new]?.repo;
        const why = x.users.length ? "Нужен для " + x.users.join(", ") : source;
        html +=
          '<div class="line"><div class="space"><b>' +
          esc(repo[x.id]?.name || x.id) +
          "</b>" +
          (why ? "<p>" + esc(why) + "</p>" : "") +
          '</div><span class="pill">' +
          esc([x.old, x.new].filter(Boolean).join(" → ")) +
          "</span></div>";
      }
    }
    const apply = !problems.length && groups.size;
    review.ready = !!apply;
    if (!groups.size && !problems.length)
      html = "<p>Уже установлены нужные версии.</p>";
    if (apply)
      html +=
        "<p>Перед записью закрой этот проект в Unity. Shelf сохранит бекап для отката через историю.</p>";
    dialog(
      title,
      html +
        '<div class="tools">' +
        (apply
          ? btn(
              "Применить · " + result.changes.length,
              "runBatch()",
              "box",
              "primary",
            )
          : "") +
        btn(apply ? "Отмена" : "Закрыть", "m.close()") +
        "</div>",
    );
  } catch (e) {
    if (currentReview === review && $("resolving"))
      $("resolving").textContent = e.message;
  }
}
async function runBatch() {
  if (busy || !currentReview?.ready) return;
  const { i, plan, when } = currentReview,
    p = P[i];
  if (when !== D.when)
    return toast("Каталог обновился. Проверь изменения заново");
  currentReview = null;
  m.close();
  busy = true;
  $("refresh").disabled = true;
  const progress = $("progress");
  progress.hidden = false;
  progress.innerHTML =
    '<span id="batchText">Подготовка…</span>' +
    (plan.includes(",")
      ? btn("Остановить после пакета", "api('batchstop');this.disabled=true")
      : "");
  let timer = setInterval(async () => {
      let t = await api("batchstatus");
      if ($("batchText") && t) $("batchText").textContent = t;
    }, 450),
    result,
    problem;
  try {
    result = await api("batch/" + i + "/0/" + plan);
    packageSelection.clear();
    queue.clear();
  } catch (e) {
    problem = e.message;
  } finally {
    clearInterval(timer);
    busy = false;
    $("refresh").disabled = false;
    progress.hidden = true;
    progress.innerHTML = "";
  }
  await scan();
  dialog(
    "Результат · " + p.name,
    "<p>" +
      esc(
        problem ||
          "Подтверждено версий " +
            result.matched +
            " из " +
            result.total +
            ". " +
            (result.issue || "Готово."),
      ) +
      "</p>" +
      btn("Закрыть", "m.close()") +
      (result
        ? btn(
            "Бекапы",
            "m.close();openProject(P.findIndex(p=>p.path===" +
              JSON.stringify(p.path) +
              "),4)",
          )
        : ""),
  );
}
function applyStores() {
  for (let r of Object.values(X.catalog)) {
    let res = X.matches?.[r.sha],
      override = linkedStores[r.sha];
    if (!("originalStore" in r)) r.originalStore = r.store;
    r.store = r.originalStore;
    let best =
      override === false
        ? null
        : override ||
          (!r.store && !r.reviewed && res?.identity && res.auto
            ? res.items[0]
            : null);
    if (best?.url) {
      r.store = "match-" + r.sha;
      X.public[r.store] = best;
    }
  }
}
let stopCovers = false,
  looking = false;
function coverCandidates() {
  const seen = new Set();
  return products
    .flatMap((g) => g.ids)
    .filter((i) => {
      const r = info(i),
        cached = X.matches[r.sha];
      if (
        !r.sha ||
        r.store ||
        linkedStores[r.sha] === false ||
        seen.has(r.sha) ||
        cached?.items?.length ||
        Date.now() / 1000 - (cached?.checked || 0) < 86400 ||
        /\b(backup|private|personal|copy)\b/i.test(pretty(i))
      )
        return false;
      if (
        r.broken ||
        ![1, 2, 3, 4, 5, 6, 7, 9, 10].includes(parseInt(r.category))
      )
        return false;
      seen.add(r.sha);
      return true;
    });
}
async function coverSweep() {
  if (looking || busy || syncing) {
    toast("Дождись завершения текущего обновления");
    return;
  }
  if (!online) {
    toast("Включи интернет в настройках обложек");
    return;
  }
  let targets = coverCandidates();
  if (!targets.length) {
    toast("Новых названий для поиска нет");
    return;
  }
  looking = busy = true;
  stopCovers = false;
  m.close();
  $("refresh").disabled = true;
  let progress = $("progress"),
    found = 0,
    errors = 0,
    done = 0;
  progress.hidden = false;
  progress.innerHTML =
    '<span id="coverStatus"></span>' +
    btn("Остановить", "stopCovers=true;this.disabled=true");
  try {
    for (let i of targets) {
      if (stopCovers || !online) break;
      $("coverStatus").textContent =
        "Обложки · " +
        (done + 1) +
        " из " +
        targets.length +
        " · найдено " +
        found +
        " ";
      let r = info(i);
      try {
        let result = await api("lookup/" + i + "/0");
        if (result.items?.length) found++;
        X.matches[r.sha] = result;
      } catch {
        errors++;
      }
      done++;
      if (done % 5 === 0 && !m.open) {
        applyStores();
        buildProducts();
        render(true);
      }
      await new Promise((resolve) => setTimeout(resolve, 700));
    }
  } finally {
    looking = busy = false;
    $("refresh").disabled = false;
    progress.hidden = true;
    progress.innerHTML = "";
    applyStores();
    buildProducts();
    if (!m.open) render(true);
    toast(
      "Проверено " + done + " · с вариантами " + found + " · ошибок " + errors,
    );
  }
}
function selectStore(i, n) {
  let r = info(i);
  linkedStores[r.sha] = n < 0 ? false : X.matches[r.sha].items[n];
  localStorage.linkedStores = JSON.stringify(linkedStores);
  applyStores();
  buildProducts();
  render(true);
  details(i);
}
function storefront(i) {
  let r = info(i),
    res = r.reviewed && !X.matches?.[r.sha]?.manual ? null : X.matches?.[r.sha],
    items = res?.items || [];
  return (
    `<div class="panel"><div class="row"><b class="space">Gumroad и Jinxxy</b>${r.store?.startsWith("match-") ? btn("Отвязать", "selectStore(" + i + ",-1)") : ""}</div><p>Поиск по названию. Процент показывает сходство слов. Проверь автора и модель.</p><div class="tools"><input class="space" id="storeQuery" maxlength="72" value="${esc(res?.query || r.title || pretty(i))}">${btn("Найти", "findStore(" + i + ",this)", "search")}</div><p id="storeStatus">${res && !items.length ? "Совпадений нет. Уточни название." : ""}</p>` +
    items
      .map(
        (x, n) =>
          `<div class="line"><div class="thumb"><img src="${esc(preview(x.pic))}"></div><div class="space">${esc(x.name)}<p>${esc(x.url.split("/")[2])} · ${x.score}%</p></div>${link(x.url, "Открыть")}${btn("Выбрать", "selectStore(" + i + "," + n + ")")}</div>`,
      )
      .join("") +
    "</div>"
  );
}
async function findStore(i, button) {
  let query = $("storeQuery").value.trim(),
    r = info(i);
  if (!online || query.length < 3) {
    $("storeStatus").textContent = online
      ? "Введи название"
      : "Включи интернет в настройках обложек";
    return;
  }
  button.disabled = true;
  $("storeStatus").textContent = "Ищу на двух витринах…";
  let hex = [...new TextEncoder().encode(query)]
    .map((x) => x.toString(16).padStart(2, "0"))
    .join("");
  try {
    let res = await api("lookup/" + i + "/0/" + hex);
    X.matches[r.sha] = res;
    if (button.isConnected && m.open) {
      details(i);
      $("findSource").open = true;
      $("storeStatus").scrollIntoView({ block: "center" });
    }
  } catch (e) {
    if (button.isConnected) {
      $("storeStatus").textContent = e.message;
      button.disabled = false;
    }
  }
}
function stopViewer() {
  disposeViewer?.();
  disposeViewer = null;
}
m.addEventListener("close", stopViewer);
async function viewer(i, id = 0) {
  dialog(
    "3D · " + pretty(i),
    `<div class="tools">${btn("К карточке", "details(" + i + ")", "back")}<div class="space"></div><div id="models"></div></div><div id="stage"><p>Читаю геометрию FBX…</p></div><p>Потяни для вращения · колесо для масштаба · двойной щелчок для сброса. Базовые текстуры при наличии · освещение студийное, без шейдеров Unity.</p>`,
  );
  const stage = $("stage");
  stage.dataset.asset = String(i);
  stage.dataset.path = A[i][0];
  stage.previousElementSibling.querySelector("button").onclick = () =>
    details(Number(stage.dataset.asset));
  try {
    let model = await api("mesh/" + i + "/" + id);
    if (!stage.isConnected || !m.open) return;
    $("models").innerHTML =
      `<select aria-label="Модель FBX" onchange="viewer(${i},this.selectedIndex)">${model.names.map((n, j) => "<option " + (j === id ? "selected" : "") + ">" + esc(n) + "</option>").join("")}</select>`;
    $("models").firstElementChild.onchange = function () {
      viewer(Number(stage.dataset.asset), this.selectedIndex);
    };
    stage.innerHTML =
      '<canvas id="meshView" width="1000" height="760"></canvas><div class="row"><span class="space">' +
      num(model.parts.reduce((n, x) => n + x[1], 0) / 3) +
      ' треугольников</span><button id="front">Спереди</button><button id="sideView">Сбоку</button><button id="rear">Сзади</button><button id="shade">Материал</button><button id="resetView">Сбросить</button></div>';
    stage.insertAdjacentHTML(
      "beforeend",
      '<details class="meshParts"><summary>Части модели · ' +
        model.parts.length +
        '</summary><div class="row">' +
        model.parts
          .map(
            ([name, count], j) =>
              '<label><input type="checkbox" checked value="' +
              j +
              '"> ' +
              esc(name || "Материал " + (j + 1)) + " · " + num(count/3) + " тр." +
              "</label>",
          )
          .join("") +
        "</div></details>",
    );
    drawModel(model);
  } catch (e) {
    stage.innerHTML = "<p>" + esc(e.message) + "</p>" + (A[i][1]==="Пакет" ? btn("Состав","inspect("+i+")","folder") : "");
  }
}
function drawModel(model) {
  let canvas = $("meshView"),
    gl = canvas.getContext("webgl2", { antialias: true, alpha: false });
  if (!gl) throw Error("Для просмотра нужен WebGL 2 в WebView2");
  let program = gl.createProgram();
  function compile(kind, source) {
    let shader = gl.createShader(kind);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS))
      throw Error(gl.getShaderInfoLog(shader));
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  compile(
    gl.VERTEX_SHADER,
    `#version 300 es
 layout(location=0) in vec3 pos;layout(location=1) in vec3 normal;
 layout(location=2) in vec2 uv;out vec2 st;
 uniform vec3 orbit;out vec3 N;
 void main(){
 vec2 a=cos(orbit.xy), b=sin(orbit.xy);
 mat3 R=mat3(1.,0.,0.,0.,a.y,b.y,0.,-b.y,a.y)*mat3(a.x,0.,-b.x,0.,1.,0.,b.x,0.,a.x);
 vec3 p=R*pos;N=R*normal;st=uv;
 gl_Position=vec4(p.xy*orbit.z*vec2(.76,1.),-p.z*.3,1.-p.z*.18);
 }`,
  );
  compile(
    gl.FRAGMENT_SHADER,
    `#version 300 es
 precision highp float; in vec3 N;out vec4 color;uniform vec3 tint;in vec2 st;uniform sampler2D albedo;uniform bool mapped;
 void main(){vec3 n=normalize(N);if(n.z<0.)n=-n;
 float key=max(0.,dot(n,normalize(vec3(-.6,.9,.65))));
 float edge=pow(1.-abs(n.z),2.6);
 float gloss=pow(max(0.,dot(n,normalize(vec3(-.32,.52,1.)))),32.);
 vec3 base=mapped?texture(albedo,st).rgb:tint;
 color=vec4(base*(.45+.56*key+.09*n.y)+vec3(.22,.25,.36)*edge+vec3(.16)*gloss,1.);}`,
  );
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS))
    throw Error("Ошибка WebGL");
  gl.useProgram(program);
  gl.enable(gl.DEPTH_TEST);
  let buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  let bytes = Uint8Array.fromBase64
    ? Uint8Array.fromBase64(model.vertices)
    : Uint8Array.from(atob(model.vertices), (x) => x.charCodeAt(0));
  gl.bufferData(gl.ARRAY_BUFFER, bytes, gl.STATIC_DRAW);
  for (let j = 0; j < 3; j++) {
    gl.enableVertexAttribArray(j);
    gl.vertexAttribPointer(j, j === 2 ? 2 : 3, gl.FLOAT, false, 32, j * 12);
  }
  const textures = new Map(),
    mapped = gl.getUniformLocation(program, "mapped"),
    blank = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, blank);
  gl.texImage2D(
    gl.TEXTURE_2D,
    0,
    gl.RGBA,
    1,
    1,
    0,
    gl.RGBA,
    gl.UNSIGNED_BYTE,
    new Uint8Array([255, 255, 255, 255]),
  );
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
  for (let [key, data] of Object.entries(model.textures || {})) {
    let img = new Image();
    img.onload = () => {
      if (!canvas.isConnected || gl.isContextLost()) return;
      let texture = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
      gl.generateMipmap(gl.TEXTURE_2D);
      textures.set(key, texture);
      draw();
    };
    img.src = "data:image/jpeg;base64," + data;
  }
  const hidden = new Set();
  for (let check of document.querySelectorAll(".meshParts input")) {
    check.onchange = () => {
      if (check.checked) hidden.delete(+check.value);
      else hidden.add(+check.value);
      draw();
    };
  }
  let yaw = 0.22,
    pitch = 0.04,
    scale = 0.88,
    shade = Object.keys(model.textures || {}).length ? 2 : 0,
    frame = 0,
    orbit = gl.getUniformLocation(program, "orbit"),
    tint = gl.getUniformLocation(program, "tint");
  function paint() {
    frame = 0;
    gl.clearColor(0.09, 0.1, 0.15, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.uniform3f(orbit, yaw, pitch, scale);
    let first = 0;
    $("shade").textContent = ["Цвета", "Глина", "Текстуры"][shade];
    model.parts.forEach(([name, n, id, color], j) => {
      gl.bindTexture(gl.TEXTURE_2D, textures.get(id) || blank);
      gl.uniform1i(mapped, shade === 2 && textures.has(id) ? 1 : 0);
      gl.uniform3fv(
        tint,
        shade !== 1 && color ? color : shade
          ? [0.87, 0.88, 0.95]
          : [
              [0.75, 0.71, 1],
              [0.55, 0.83, 0.98],
              [0.9, 0.65, 0.79],
              [0.57, 0.82, 0.76],
            ][j % 4],
      );
      if (!hidden.has(j)) gl.drawArrays(gl.TRIANGLES, first, n);
      first += n;
    });
  }
  function draw() {
    if (!frame) frame = requestAnimationFrame(paint);
  }
  for (let [key, angle] of [
    ["front", 0],
    ["sideView", Math.PI / 2],
    ["rear", Math.PI],
  ])
    $(key).onclick = () => {
      yaw = angle;
      pitch = 0;
      draw();
    };
  canvas.onpointerdown = (e) => canvas.setPointerCapture(e.pointerId);
  canvas.onpointermove = (e) => {
    if (canvas.hasPointerCapture(e.pointerId)) {
      yaw += e.movementX * 0.01;
      pitch = Math.max(-1.57, Math.min(1.57, pitch + e.movementY * 0.01));
      draw();
    }
  };
  canvas.onwheel = (e) => {
    e.preventDefault();
    scale = Math.max(0.24, Math.min(6, scale * Math.exp(-e.deltaY * 0.001)));
    draw();
  };
  canvas.ondblclick = $("resetView").onclick = () => {
    yaw = 0.22;
    pitch = 0.04;
    scale = 0.88;
    draw();
  };
  $("shade").onclick = () => {
    shade = (shade + 1) % (textures.size ? 3 : 2);
    draw();
  };
  disposeViewer = () => {
    cancelAnimationFrame(frame);
    gl.deleteBuffer(buf);
    gl.deleteProgram(program);
    gl.getExtension("WEBGL_lose_context")?.loseContext();
  };
  paint();
}
