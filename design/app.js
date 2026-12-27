// The screens of Blit and Blitfin, drawn as a page to decide how they look. It plays nothing
// and asks no server: what it shows is made up (`data.js`, `art.js`).

const view = document.getElementById("app");
const el = (strings, ...values) => String.raw({ raw: strings }, ...values.map((v) => (Array.isArray(v) ? v.join("") : v ?? "")));

// ---- Parts ----

const lockup = (which) => `${mark(which, 1.625)}<span>blit${which === "blitfin" ? "<b>fin</b>" : ""}</span>`;

// The group somebody watches with (docs/decisions/0071): that it is on, how many are in
// it, and the way to what there is to do about it.
const GROUP = { name: "Marta's group", with: "With Jonas and Ines", members: 3 };
const together = (to) =>
  `<a class="with" href="#/${to}" data-f aria-label="Watching together, ${GROUP.members} here">${sign("users")}<b>${GROUP.members}</b></a>`;

function bar(here, solid, grouped) {
  return el`<header class="bar ${solid ? "solid" : ""}">
    <a class="brand" href="#/home" data-f>${lockup("blitfin")}</a>
    <nav class="nav">${["Home", ...LIBRARIES].map(
      (name) => `<a href="#/${name === "Home" ? "home" : "library"}" data-f ${name === here ? 'aria-current="page"' : ""}>${name}</a>`,
    )}</nav>
    <div class="end">
      <a class="ib" href="#/search" data-f aria-label="Search">${sign("search")}</a>
      ${grouped ? together("home?group") : ""}
      <a class="me" href="#/home?menu" data-f aria-label="Marta">${face("Marta", 2.25)}</a>
    </div>
  </header>${tabs(here, grouped)}`;
}

// The bar along the bottom of a narrow window, a phone held upright, in the top bar's
// place: a sign over a word, the libraries as one thing.
function tabs(here, grouped) {
  const tab = (name, to, mark, on) =>
    `<a href="#/${to}" data-f ${on ? 'aria-current="page"' : ""}>${mark}<span>${name}</span></a>`;
  return el`<nav class="tabbar">
    ${tab("Home", "home", sign("home", 1.375), here === "Home")}
    ${tab("Libraries", "home?libraries", sign("film", 1.375), LIBRARIES.includes(here))}
    ${tab("Search", "search", sign("search", 1.375), here === "Search")}
    ${grouped ? `<a class="on" href="#/home?group" data-f>${sign("users", 1.375)}<span>Group</span></a>` : ""}
    ${tab("More", "home?menu", face("Marta", 1.5), false)}
  </nav>`;
}

function meta(it) {
  return el`<div class="meta">
    <span class="score">${sign("star", 0.875)}${it.score}</span><span>${it.year}</span>
    <span>${it.kind === "show" ? `${it.seasons} seasons` : length(it.mins)}</span>
    <span class="badge">${it.rated}</span>${it.tags.map((tag) => `<span class="badge">${tag}</span>`)}
    <span>${it.genres.join(", ")}</span>
  </div>`;
}

function wide(it, { line = it.title, sub = "", to = "player", picture = backdrop(it), left = it.progress, size = "" } = {}) {
  return el`<a class="tile ${size}" href="#/${to}" data-f>
    <div class="pic"><img src="${picture}" alt=""><div class="shade"></div>
      <div class="name ${left ? "has-progress" : ""}">${it.title}</div>
      ${left ? `<div class="progress"><i style="width:${left * 100}%"></i></div>` : ""}
    </div>
    <div class="cap"><b>${line}</b><span>${sub}</span></div>
  </a>`;
}

function tall(it) {
  const mark = it.watched ? `<span class="seen">${sign("check", 0.875)}</span>` : it.unplayed ? `<span class="count">${it.unplayed}</span>` : "";
  return el`<a class="tile poster" href="#/item/${it.id}" data-f aria-label="${it.title}">
    <div class="pic"><img src="${poster(it)}" alt=""><div class="shade"></div><div class="name">${it.title}</div>
      <div class="at-top">${it.fresh ? '<span class="new">NEW</span>' : "<span></span>"}${mark}</div>
    </div>
  </a>`;
}

const shelf = (title, tiles, all) => el`<section class="shelf">
  <header><h2>${title}</h2>${all ? `<a href="#/${all}" data-f>See all${sign("forth", 0.875)}</a>` : ""}</header>
  <div class="strip">${tiles}</div>
</section>`;

const row = (icon, label, end = "", more = "") =>
  `<button class="row ${more}" data-f>${icon ? sign(icon) : ""}<span>${label}</span>${end ? `<span class="end">${end}</span>` : ""}</button>`;
const tick = sign("check");
const steps = (on, of = 6) => `<span class="steps">${Array.from({ length: of }, (_, i) => `<i class="${i < on ? "on" : ""}"></i>`).join("")}</span>`;
const toggle = (on) => `<span class="switch ${on ? "on" : ""}"></span>`;

// ---- Blitfin ----

const FEATURED = ["quiet-orbit", "midnight-arcade", "harbor-lights"];
let featured = 0;

function hero(it) {
  return el`<section class="hero">
    <div class="art"><img src="${backdrop(it)}" alt=""></div><div class="scrim-l"></div><div class="scrim-b"></div>
    <div class="say">
      <div class="display">${it.title}</div>${meta(it)}<p class="about">${it.about}</p>
      <div class="actions">
        <a class="btn white" href="#/player" data-f data-first>${sign("play")}${it.progress ? "Resume" : "Play"}</a>
        <a class="btn glass" href="#/item/${it.id}" data-f>${sign("info")}More info</a>
      </div>
    </div>
    <div class="pager">${FEATURED.map((_, i) => `<i class="${i === featured ? "on" : ""}"></i>`)}</div>
  </section>`;
}

const movies = () => LIBRARY.filter((it) => it.kind === "movie");
const shows = () => LIBRARY.filter((it) => it.kind === "show");

function home(_, state) {
  const lead = item(FEATURED[featured]), harbor = item("harbor-lights");
  const going = [
    wide(harbor, { line: "S2 · E4 · A Quiet Tide", sub: "29 min left", picture: still(harbor, 4), left: 0.42 }),
    wide(item("quiet-orbit"), { sub: "1h 23m left" }),
    wide(item("salt-and-ember"), { sub: "34 min left" }),
    wide(item("field-notes"), { line: "S4 · E2 · Brackish", sub: "Next up", picture: still(item("field-notes"), 2), left: 0 }),
    wide(item("static"), { line: "S1 · E6 · Carrier Wave", sub: "Next up", picture: still(item("static"), 6), left: 0 }),
  ];
  const libraries = LIBRARIES.map((name, i) =>
    wide({ ...LIBRARY[[2, 12, 11, 8][i]], title: name }, { line: ["12 films", "4 series", "3 collections", "2 playlists"][i], to: "library", size: "lib" }));
  const body =
    state === "loading"
      ? `<div class="empty loading" style="padding-top:11rem">${mark("blitfin", 3.5)}<span class="quiet">Asking Attic</span></div>`
      : el`<div style="--tint:${tintOf(lead)}">${hero(lead)}<main class="under">
          ${shelf("Continue watching", going)}
          ${shelf("New in Movies", movies().map(tall), "library")}
          ${shelf("New in Shows", shows().concat(shows()).map(tall), "library")}
          ${shelf("Libraries", libraries)}
        </main></div>`;
  return bar("Home", state === "loading", ["group", "add"].includes(state)) + body + (HOME_OVER[state]?.() ?? "");
}

// The list of more, under the face: who is signed in and where, the search, what the place
// has to do (`here`, rows of a library), what is done to the card the selection is on,
// watching together, what is set, and who sits here. A line between one part and the next.
const more = (here = "", card = "The Quiet Orbit") => el`<div class="pop panel" data-scope>
    <div class="who">${face("Marta", 3)}<div><b>Marta</b><span class="quiet small">${SERVER.name} · ${SERVER.address}</span></div></div>
    <div class="sep"></div>
    ${row("search", "Search")}
    <div class="sep"></div>
    ${here}${here && '<div class="sep"></div>'}
    ${row("again", "Play from the start", card)}
    <div class="sep"></div>
    ${row("users", "Watch together")}
    <div class="sep"></div>
    ${row("options", "Settings")}
    ${row("keys", "Keyboard shortcuts", "<kbd>?</kbd>")}
    <div class="sep"></div>
    ${row("user", "Switch user")}
    ${row("leave", "Sign out", "", "danger")}
  </div>`;

const HOME_OVER = {
  menu: () => more(),
  // The libraries, each to go to: what the bar along the bottom of a narrow window has
  // for them.
  libraries: () => el`<div class="pop panel" data-scope>
    <div class="group">Libraries</div>
    ${LIBRARIES.map((name) => row("", name))}
  </div>`,
  // The server's groups, to join one, after the way to start one.
  together: () => el`<div class="pop panel" data-scope>
    <div class="group">Watch together</div>
    ${row("", "Start a group")}
    ${row("", "Jonas's group", "2")}
    ${row("", "Film club", "4")}
  </div>`,
  // In one: which, with whom, and what there is to do about it. The way back to what it
  // plays is there for who left its player.
  group: () => el`<div class="pop panel" data-scope>
    <div class="group">${GROUP.name} · ${GROUP.with}</div>
    ${row("", "Stay in the group")}
    ${row("", "Watch what the group plays")}
    ${row("", "Shuffle", toggle(false))}
    ${row("", "Repeat", "Off")}
    <div class="sep"></div>
    ${row("", "Leave the group")}
  </div>`,
  // The list of more while the group plays something: what the selection is on can be put
  // after what plays, or at the end, and what plays plays on.
  add: () => el`<div class="pop panel" data-scope>
    <div class="who">${face("Marta", 3)}<div><b>Marta</b><span class="quiet small">${SERVER.name} · ${SERVER.address}</span></div></div>
    <div class="sep"></div>
    ${row("search", "Search")}
    <div class="sep"></div>
    ${row("again", "Play from the start", "The Quiet Orbit")}
    ${row("next", "Play next", "The Quiet Orbit")}
    ${row("plus", "Play last", "The Quiet Orbit")}
    <div class="sep"></div>
    ${row("users", `Watching together: ${GROUP.name}`)}
    <div class="sep"></div>
    ${row("options", "Settings")}
    ${row("keys", "Keyboard shortcuts", "<kbd>?</kbd>")}
    <div class="sep"></div>
    ${row("user", "Switch user")}
    ${row("leave", "Sign out", "", "danger")}
  </div>`,
  keys: () => el`<div class="hud">
    <span><kbd>enter</kbd>play</span><span><kbd>i</kbd>about</span><span><kbd>w</kbd>watched</span>
    <span><kbd>f</kbd>favourite</span><span><kbd>/</kbd>search</span><span><kbd>m</kbd>more</span><span><kbd>?</kbd>hide these</span>
  </div>`,
  pad: () => el`<div class="hud">
    <span><span class="pad">X</span>watched</span><span><span class="pad">Y</span>about</span><span><span class="pad">LS</span>favourite</span>
    <span><span class="pad">View</span>search</span><span><span class="pad">Menu</span>more</span>
  </div>`,
  leave: () => el`<div class="veil" data-scope><div class="dialog panel">
    <h2>Sign out of Attic?</h2>
    <p>Marta's name stays on the list of who signed in here. The password is asked for again.</p>
    <div class="actions"><button class="btn plain" data-f data-first>Stay</button><button class="btn danger" data-f>Sign out</button></div>
  </div></div>`,
};

function library(_, state) {
  const narrowed = state === "narrowed";
  const all = movies().concat(movies().slice(5), movies().slice(0, 9), movies().slice(7));
  const list = narrowed ? all.filter((it) => it.genres.includes("Drama") && !it.watched) : all;
  // The lists over a library, each under what it is of. What narrows it is one list whose
  // rows lead on: the first takes all of it away, the others say how each is set.
  const ticked = `<span class="tick">${tick}</span>`;
  const over = {
    menu: () => more(row("down", "Go to a letter") + row("filter", "Filter") + row("sort", "Sort")),
    filter: () => el`<div class="pop panel" style="top:8.75rem" data-scope>
      <div class="group">Filter</div>
      ${row("close", "Everything")}
      ${row("film", "Genre", `Any${sign("forth", 1)}`)}
      ${row("clock", "Year", `Any${sign("forth", 1)}`)}
      ${row("eye", "Show", `Everything${sign("forth", 1)}`)}
    </div>`,
    genre: () => el`<div class="pop panel" style="top:8.75rem;max-height:23rem;overflow-y:auto" data-scope>
      <div class="group">Genre</div>
      ${["any genre", ...GENRES].map((name) => row("", name, name === "Drama" ? ticked : ""))}
    </div>`,
    sort: () => el`<div class="pop panel" style="top:8.75rem" data-scope>
      <div class="group">Sort</div>
      ${["by name", "newest first", "latest release first", "best rated first"].map((name, i) => row("", name, i === 0 ? ticked : ""))}
    </div>`,
    // More rows than show: said beside what the list is of.
    letter: () => el`<div class="pop panel" style="top:8.75rem;max-height:30rem;overflow-y:auto" data-scope>
      <div class="group between">Go to a letter<span>27 in all</span></div>
      ${["0–9", ..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((letter) => row("", letter))}
    </div>`,
  };
  return (
    bar("Movies", true) +
    el`<main class="page" style="--tint:${tintOf(item("northbound"))}">
      <div class="page-head">
        <a class="ib" href="#/home" data-f aria-label="Back">${sign("back", 1.375)}</a>
        <h1>Movies</h1><span class="quiet">${list.length} items</span>
        <div class="end">
          <a class="chip ${narrowed ? "on" : ""}" href="#/library?filter" data-f data-first>${sign("filter", 1.125)}${narrowed ? "Filter: Drama, unwatched" : "Filter"}</a>
          <a class="chip" href="#/library?sort" data-f>${sign("sort", 1.125)}Sort</a>
        </div>
      </div>
      <div class="grid">${list.map(tall)}</div>
    </main>` +
    (over[state]?.() ?? "")
  );
}

function about(id) {
  const it = item(id), series = it.kind === "show";
  const resume = series ? "Resume S2 · E4" : it.progress ? "Resume" : "Play";
  const facts = el`<div class="facts">
    <div><span>Genres</span><br>${it.genres.join(", ")}</div>
    <div><span>Audio</span><br>English · 5.1, Português · Stereo</div>
    <div><span>Subtitles</span><br>English, Português</div>
  </div>`;
  const below = series
    ? el`<div class="tabs">${[1, 2, 3].map((n) => `<button class="chip ${n === 2 ? "on" : ""}" data-f>Season ${n}</button>`)}</div>
        <div class="episodes">${EPISODES.map(
          (ep) => el`<a class="episode" href="#/player" data-f>
            <span class="n">${ep.n}</span>
            <div class="pic"><img src="${still(it, ep.n)}" alt="">${ep.progress ? `<div class="progress"><i style="width:${ep.progress * 100}%"></i></div>` : ""}
              ${ep.watched ? `<div class="at-top"><span></span><span class="seen">${sign("check", 0.875)}</span></div>` : ""}</div>
            <div><b>${ep.title}</b><p>${ep.about}</p></div>
            <span class="end">${ep.progress ? `${Math.round(ep.mins * (1 - ep.progress))} min left` : `${ep.mins} min`}</span>
          </a>`,
        )}</div>`
    : shelf("More like this", LIBRARY.filter((other) => other !== it && other.genres.some((g) => it.genres.includes(g))).map(tall));
  return (
    bar(series ? "Shows" : "Movies") +
    el`<div style="--tint:${tintOf(it)}"><section class="item-top">
      <a class="ib page-back" href="#/library" data-f aria-label="Back">${sign("back")}</a>
      <div class="art"><img src="${backdrop(it)}" alt=""></div><div class="scrim-l"></div><div class="scrim-r"></div><div class="scrim-b"></div>
      <div class="say">
        <div class="display mid">${it.title}</div>${meta(it)}<p class="about">${it.about}</p>
        <div class="actions">
          <a class="btn white" href="#/player" data-f data-first>${sign("play")}${resume}</a>
          ${it.progress || series ? `<a class="btn glass" href="#/player" data-f>${sign("again")}From the start</a>` : ""}
          <button class="btn glass round" data-f aria-label="Favourite">${sign("heart")}</button>
          <button class="btn glass round ${it.watched ? "on" : ""}" data-f aria-label="Watched">${sign("check")}</button>
        </div>
      </div>${facts}
    </section>
    <main class="under">${below}</main></div>`
  );
}

function search(_, state) {
  const none = state === "none", typed = none ? "qzx" : "the";
  const found = LIBRARY.filter((it) => it.title.toLowerCase().includes(typed));
  return (
    bar("Search", true) +
    el`<main class="page">
      <div class="field big" style="margin-bottom:1.75rem">${sign("search", 1.375)}<input value="${typed}" aria-label="Search" data-f data-first>
        <button class="ib" aria-label="Clear" data-f>${sign("close", 1.125)}</button></div>
      ${
        none
          ? `<div class="empty"><h2>Nothing found for “qzx”</h2><p class="quiet">Check the spelling, or try fewer letters.</p></div>`
          : el`<section class="shelf" style="padding-top:0"><header style="padding:0"><h2>Movies</h2></header></section>
              <div class="grid" style="margin-bottom:2rem">${found.filter((it) => it.kind === "movie").map(tall)}</div>
              <section class="shelf" style="padding-top:0"><header style="padding:0"><h2>Shows</h2></header></section>
              <div class="grid">${found.filter((it) => it.kind === "show").map(tall)}</div>`
      }
    </main>`
  );
}

function player(_, state) {
  const show = item("harbor-lights"), paused = state === "paused";
  const ib = (name, label, size = 1.375, more = "") => `<button class="ib ${more}" data-f aria-label="${label}">${sign(name, size)}</button>`;
  // A list is a panel over the controls' right end, as high as it needs and no higher
  // than the window has room for: the picture stays, and so do the controls. One that
  // was got to from another has the way back before its name.
  const list = (name, rows, from = "") => el`<aside class="list panel" data-scope>
    <header>${from ? `<a class="ib" href="#/player?${from}" data-f aria-label="Back">${sign("back", 1.125)}</a>` : ""}<h2>${name}</h2></header>${rows}</aside>`;
  const on = `<span class="tick">${tick}</span>`;
  const leads = (to, label, stands = "") => `<a class="row" href="#/player?${to}" data-f><span>${label}</span><span class="end">${stands}${sign("forth", 0.875)}</span></a>`;
  const sheets = {
    // A list of tracks has the tracks and nothing else. One goes by its language; what
    // tells two of a language apart is said small under it, and two that would read
    // the same are counted ("English 2"). A number for a title is not said.
    audio: list("Audio", el`<div class="rows">
      ${row("", "English<small>5.1 · Dolby Digital</small>", on)}
      ${row("", "English<small>Commentary · Stereo · AAC</small>")}
      ${row("", "Portuguese<small>Stereo · AAC</small>")}</div>`),
    subtitles: list("Subtitles", el`<div class="rows">
      ${row("", "Off")}${row("", "English", on)}${row("", "English 2")}${row("", "English<small>SDH</small>")}${row("", "English<small>Forced</small>")}
      ${row("", "Spanish")}${row("", "Portuguese")}${row("", "Unknown language")}${row("", "Arabic<small>SRT · External</small>")}${row("", "Czech<small>SRT · External</small>")}</div>`),
    // Everything there is to set about what plays: a row to each thing, how it is set,
    // and the way to all it can be. How subtitles look is here, not under however many
    // subtitles a file has.
    options: list("Options", el`${leads("quality", "Quality", "1080p")}${leads("speed", "Speed", "1×")}
      ${leads("look", "Subtitle appearance")}
      ${row("", "Pass sound through to a receiver", toggle(false))}
      ${row("", "Picture in picture", toggle(true))}
      ${row("", "Keyboard shortcuts", "<kbd>?</kbd>")}`),
    look: list("Subtitle appearance", el`${row("", "Size", steps(3))}
      ${row("", "Colour", "Yellow")}${row("", "Opacity", "100%")}${row("", "Weight", "Regular")}
      ${row("", "Edge", "Shadow")}${row("", "Edge colour", "Black")}${row("", "Background", "Dim")}${row("", "Position", "Bottom")}`, "options"),
    quality: list("Quality", el`<div class="group plain">Converted to 1080p · 8 Mbps</div>
      ${row("", "Original")}${row("", "4K")}${row("", "1080p", on)}${row("", "720p")}${row("", "480p")}`, "options"),
    speed: list("Speed", el`${row("", "0.5×")}${row("", "0.75×")}${row("", "1×", on)}${row("", "1.25×")}${row("", "1.5×")}${row("", "1.75×")}${row("", "2×")}`, "options"),
    group: list("Watching together", el`<div class="group">${GROUP.name} · ${GROUP.with}</div>
      ${row("", "Stay in the group")}${row("", "Shuffle", toggle(false))}${row("", "Repeat", "Off")}
      <div class="sep"></div>${row("", "Leave the group")}`),
  };
  const floats = {
    skip: `<div class="float"><button class="btn white" data-f data-first>${sign("skip")}Skip intro</button></div>`,
    next: el`<div class="float nextup panel">
      <div class="pic"><img src="${still(show, 5)}" alt=""></div>
      <div><span class="quiet small">Next in 12 s</span><b style="display:block">S2 · E5 · Night Ferry</b>
        <div class="actions"><button class="btn white" data-f data-first>${sign("play", 1)}Play now</button><button class="btn plain" data-f>Stay</button></div></div>
    </div>`,
  };
  return el`<div class="player">
    <div class="frame"><img src="${still(show, 4)}" alt=""></div>
    ${paused ? `<div class="dim"></div><div class="paused"><div class="display mid">${show.title}</div><b>S2 · E4 · A Quiet Tide</b><p class="about">${EPISODES[3].about}</p></div>` : ""}
    <div class="top">
      <a class="ib" href="#/item/harbor-lights" data-f aria-label="Back">${sign("back", 1.375)}</a>
      ${paused ? "" : `<div><b>${show.title}</b><span class="soft">S2 · E4 · A Quiet Tide</span></div>`}
      ${state === "group" ? together("player") : ""}
    </div>
    ${floats[state] ?? ""}
    <div class="bottom">
      <div class="seek">
        <span class="time">21:34</span>
        <div class="track"><div class="loaded" style="width:61%"></div><div class="played" style="width:42%"></div><div class="knob" style="left:42%"></div>
          ${state === "peek" ? `<div class="peek" style="left:63%"><div class="pic"><img src="${still(show, 9)}" alt=""></div><span class="time">32:10</span></div>` : ""}
        </div>
        <span class="time">-29:26</span>
      </div>
      <div class="ctl">
        ${ib("previous", "Previous")}${ib("rewind", "Back ten seconds")}
        <a class="ib" href="#/player${paused ? "" : "?paused"}" data-f data-first aria-label="${paused ? "Play" : "Pause"}">${sign(paused ? "play" : "pause", 1.75)}</a>
        ${ib("forward", "On thirty seconds")}${ib("next", "Next")}
        <span class="vol">${ib("volume", "Mute")}<div class="track"><div class="played" style="width:70%"></div><div class="knob" style="left:70%"></div></div></span>
        <span class="gap"></span>
        <a class="ib" href="#/player?subtitles" data-f aria-label="Subtitles">${sign("subtitles", 1.375)}</a>
        <a class="ib" href="#/player?audio" data-f aria-label="Audio">${sign("audio", 1.375)}</a>
        <a class="ib" href="#/player?options" data-f aria-label="Options">${sign("options", 1.375)}</a>
        ${ib("fullscreen", "Full screen")}
      </div>
    </div>
    ${sheets[state] ?? ""}
  </div>`;
}

// ---- Signing in ----

const BOARD = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm._@"];

// Everything there is to set, in one place: a row to each, how it is set now at its end.
// Up and down go from row to row, left and right change the one the selection is on, as
// in a game's settings; a switch flips when picked. Beside the rows, what the selected
// one does, and for how subtitles look a line of them as they will be drawn. How each row
// is set ends at one line.
// A row of several, for a pointer and the keys: what it is, and the sign that says there
// is a list of them all, which picking the row opens under its end (docs/decisions/0077).
// The sign stands where it stands whatever the row is set to.
const pick = (value, all, on) =>
  `<span class="pick"><b>${value}</b>${sign("down", 0.875)}</span>` +
  (all ? `<span class="options panel">${all.map((name) => `<span class="row ${name === on ? "lit" : ""}">${name}${name === value ? `<span class="end tick">${tick}</span>` : ""}</span>`).join("")}</span>` : "");
// For a controller, which goes through them where they stand: the ways to turn it, on the
// selected row only, as far apart as the longest of them needs, so that they hold still.
const turn = (value, room = 7) => `<span class="turn">${sign("back", 0.875)}<b style="min-width:${room}rem">${value}</b>${sign("forth", 0.875)}</span>`;
const fixed = (end) => `<span class="fixed">${end}</span>`;
// What each row does. Beside the rows it is said of the one the keys are on; under a
// finger, where no row is that one, under every row's name.
const DOES = {
  "Video quality": "The biggest picture a video plays at: 4K, 1080p (Full HD), 720p (HD) or 480p. The server makes a bigger one smaller, which costs it work. Original plays every file as it is.",
  "Skip intros and credits": "Goes past intros, recaps and credits without asking, where the server knows of them. Off, a button offers to skip each.",
  "Play the next episode": "At the end of an episode the next one starts by itself. Off, the episode stays at its end and the next one waits to be asked for.",
  "Jump back and forward": "How far left and right go in what plays, and a controller's ways to move.",
  "Pass surround sound through": "Hands Dolby and DTS sound to the audio device as it is, for a receiver or a sound bar to decode. Leave it off for headphones and plain speakers.",
  Size: "How big subtitles are written. They go with the size of everything until they are set here.",
  Colour: "What subtitles are written in.",
  Opacity: "How much of the letters there is. Less lets the picture through them, for a dark room they are too bright in.",
  Weight: "How heavy the letters are.",
  Edge: "What is around the letters, to tell them from the picture.",
  "Edge colour": "The colour of the line around the letters, or of their shadow.",
  Background: "What is behind the words, where the picture is too bright for them.",
  Position: "How high the lines stand. Higher keeps them on a screen that cuts its bottom off, and out of the black under a picture wider than the screen.",
  "Size of everything": "How big everything is drawn: bigger for a television across the room. Nothing gets bigger than the window has room for.",
  "Clear what is kept": "Takes away the pictures and the server's answers kept on this device to start quicker. Everything is fetched again when it is needed. Nothing that was set here is lost, and nobody is signed out.",
};
const set = (label, end, on) => `<button class="row set" data-f ${on ? "data-first" : ""}><span>${label}<small class="does">${DOES[label] ?? ""}</small></span><span class="end">${end}</span></button>`;

// Its sections, a name to each along the top as the bar has the libraries: one shows at a
// time, with only its own rows. Up from the first row is on the names, where left and
// right go from section to section; tab, and a controller's two upper buttons, do from
// anywhere.
const SECTIONS = ["Playback", "Subtitles", "General"];
const QUALITIES = ["Original", "4K", "1080p", "720p", "480p"];

// Both programs have the screen (docs/decisions/0077): Blit's is how subtitles look and
// how big everything is, with nothing about a server.
function settings(_, state, blit) {
  const names = blit ? SECTIONS.slice(1) : SECTIONS;
  const at = { subtitles: "Subtitles", general: "General" }[state] ?? names[0];
  // With a controller in use a row of several is gone through where it stands.
  const pad = state === "pad", open = state === "list";
  const one = (value, room) => (pad ? turn(value, room) : pick(value));
  const rows = {
    Playback: [
      set("Video quality", open ? pick("1080p", QUALITIES, "720p") : one("1080p", 5), true),
      set("Skip intros and credits", fixed(toggle(true))),
      set("Play the next episode", fixed(toggle(true))),
      set("Jump back and forward", one("10 seconds", 6)),
      set("Pass surround sound through", fixed(toggle(false))),
    ],
    Subtitles: [
      set("Size", fixed(steps(3))),
      set("Colour", pick("Yellow"), true),
      set("Opacity", pick("100%")),
      set("Weight", pick("Regular")),
      set("Edge", pick("Shadow")),
      set("Edge colour", pick("Black")),
      set("Background", pick("Dim")),
      set("Position", pick("Bottom")),
    ],
    General: [
      set("Size of everything", fixed(steps(3)), true),
      blit ? "" : set("Clear what is kept", `<span class="pick go">Pictures and answers${sign("forth", 0.875)}</span>`),
      `<p class="quiet small about">${blit ? "Blit 0.2.0" : `Blitfin 0.2.0 · Marta on ${SERVER.address}`}</p>`,
    ],
  }[at];
  const says = {
    Playback: ["Video quality", "The biggest picture a video plays at: 4K, 1080p (Full HD), 720p (HD) or 480p. The server makes a bigger one smaller, which costs it work. Original plays every file as it is."],
    Subtitles: ["Colour", "What subtitles are written in."],
    General: ["Size of everything", "How big everything is drawn: bigger for a television across the room. Nothing gets bigger than the window has room for."],
  }[at];
  const to = { Playback: "", Subtitles: "?subtitles", General: "?general" };
  const screen = blit ? "blit-settings" : "settings";
  return el`<main class="page settings">
    <div class="page-head">
      <a class="ib" href="#/${blit ? "blit" : "home"}" data-f aria-label="Back">${sign("back", 1.375)}</a>
      <h1>Settings</h1>
    </div>
    <div class="nav sections">${names.map((name) => `<a href="#/${screen}${name === names[0] ? "" : to[name]}" data-f ${name === at ? 'aria-current="page"' : ""}>${sign({ Playback: "play", Subtitles: "subtitles" }[name] ?? "options", 1.375)}<span>${name}</span></a>`)}</div>
    <div class="sets">
      <div class="rows">${rows}</div>
      <aside class="says">
        ${at === "Subtitles" ? `<div class="sample"><img src="${backdrop(LIBRARY[0])}" alt=""><span class="line">Is anybody there?</span></div>` : ""}
        <b>${says[0]}</b><p>${says[1]}</p>
      </aside>
    </div>
  </main>`;
}

const wall = (over = "") => el`<div class="wall">
  <div class="posters">${LIBRARY.concat(LIBRARY).slice(0, 20).map((it) => `<div class="pic"><img src="${poster(it)}" alt=""></div>`)}</div>
  <div class="scrim-r"></div><div class="scrim-u"></div>
  ${over || `<div class="say"><div class="brand">${mark("blitfin", 2.75)}<span>blit<b>fin</b></span></div>
    <div class="display mid">Your films and shows, from your own server.</div></div>`}
</div>`;

const server = () => el`<div class="gate">${wall()}
  <div class="form">
    <h2>Choose a server</h2>
    <div><label class="over">Found on this network</label>
      <a class="row card" href="#/who" data-f data-first>${sign("server")}<span>${SERVER.name}<small>${SERVER.address} · Jellyfin ${SERVER.version}</small></span><span class="end">${sign("forth", 1)}</span></a>
      <a class="row card" href="#/who" data-f>${sign("server")}<span>Den<small>192.168.1.31:8096 · Jellyfin 12.4</small></span><span class="end">${sign("forth", 1)}</span></a></div>
    <div class="or">or</div>
    <div><label class="over" for="address">Address</label><div class="field"><input id="address" placeholder="media.example:8096" data-f></div></div>
    <a class="btn plain wide" href="#/who" data-f>Connect</a>
  </div>
</div>`;

function signin(_, state) {
  const typing = state === "board";
  const dock = el`<div class="dock panel" data-scope>
    <div class="typed">mar<i></i></div>
    <div class="board">${BOARD.map((keys) => [...keys].map((key) => `<button data-f ${key === "t" ? "data-first" : ""}>${key}</button>`).join(""))}
      <button class="w2" data-f aria-label="Capitals">${sign("up", 1)}</button><button class="w4" data-f>space</button>
      <button class="w2" data-f aria-label="Take one away">${sign("erase", 1.125)}</button><button class="w2" data-f>Done</button></div>
  </div>`;
  return el`<div class="gate">${wall(typing ? dock : "")}
    <div class="form">
      <div><h2>Sign in to ${SERVER.name}</h2><p class="quiet small">${SERVER.address}&emsp;<a class="soft" href="#/server" data-f>Another server</a></p></div>
      <div><label class="over" for="name">Name</label><div class="field"><input id="name" value="${typing ? "mar" : "marta"}" data-f data-first></div></div>
      <div><label class="over" for="word">Password</label><div class="field"><input id="word" type="password" value="${typing ? "" : "lanterns"}" data-f>
        <button class="ib" data-f aria-label="Show the password">${sign("eye", 1.125)}</button></div></div>
      <a class="btn white wide" href="#/home" data-f>Sign in</a>
      <div class="or">or</div>
      <a class="btn plain wide" href="#/code" data-f>${sign("code")}Use a code from another device</a>
    </div>
  </div>`;
}

const code = (id, state) => el`<div class="whos">
  <div class="brand">${lockup("blitfin")}</div>
  <div style="text-align:center;display:grid;gap:.5rem"><h1>Enter this code</h1>
    <p class="soft" style="max-width:26rem">On a device that is signed in to ${SERVER.name}: Settings, then Quick Connect. This screen goes on by itself.</p></div>
  <div class="digits num">${[...(state === "asking" ? "      " : "482913")].map((digit) => `<b>${digit}</b>`)}</div>
  <div class="loading">${mark("blitfin", 1.75)}<span class="quiet">${state === "asking" ? `Asking ${SERVER.name} for a code` : "Waiting to be let in"}</span></div>
  <a class="btn plain" href="#/signin" data-f data-first>Give up</a>
</div>`;

const who = () => el`<div class="whos">
  <div class="brand">${lockup("blitfin")}</div>
  <h1>Who is watching?</h1>
  <div class="people">
    ${USERS.map((name, i) => `<a class="person" href="#/home" data-f ${i ? "" : "data-first"}>${face(name, 7.5)}<span>${name}</span></a>`)}
    <a class="person" href="#/signin" data-f><span class="add">${sign("plus", 2)}</span><span>Somebody else</span></a>
  </div>
  <p class="quiet small">${SERVER.name} · ${SERVER.address}&emsp;<a class="soft" href="#/server" data-f>Another server</a></p>
</div>`;

// ---- Blit ----

function blit(_, state) {
  const held = state === "held", pad = state === "pad";
  return el`<div class="start ${held ? "held" : ""}">
    <span class="corner">${pad ? '<span class="pad">Menu</span>' : ""}<a class="ib" href="#/blit-settings" data-f aria-label="Settings">${sign("options")}</a></span>
    <div class="in">
    ${mark("blit", 6.5)}
    <h1>${held ? "Drop to play" : "Play a video"}</h1>
    <p class="soft">${held ? "A folder opens as a list." : pad ? "Pick one from your folders." : "Drop a file or a folder here, or open one."}</p>
    <a class="btn white" href="#/files" data-f data-first>${pad ? '<span class="pad">A</span>Browse…' : `${sign("folder")}Open…`}</a>
  </div></div>`;
}

const files = () =>
  el`<header class="bar solid"><a class="brand" href="#/blit" data-f>${lockup("blit")}</a>
    <div class="end"><a class="ib" href="#/blit-settings" data-f aria-label="Settings">${sign("options")}</a></div></header>
  <main class="page">
    <div class="page-head"><h1>Films</h1><span class="path">${["Volumes", "Media"].map((part) => `${part}${sign("forth", 0.875)}`)}Films</span></div>
    <div class="files">
      <button class="row" data-f>${sign("up")}<span class="soft">Up to Media</span></button>
      ${FILES.map((file, i) => `<a class="row ${file.folder ? "folder" : ""}" href="#/player" data-f ${i === 2 ? "data-first" : ""}>${sign(file.folder ? "folder" : "film")}<span>${file.name}</span><span class="end">${file.note}</span></a>`)}
    </div>
  </main>`;

// ---- What the brand is ----

const SWATCHES = [
  ["Ground", "#0b0b0d", "What everything stands on. It takes a tint from the artwork in front."],
  ["Surface", "#18191d", "A panel: a menu, a list to pick from, a dialog."],
  ["Raised", "#23242a", "Where a picture is to come, a field, a chip."],
  ["Text", "#f4f5f6", "What is read. Softer and quieter steps for what stands beside it."],
  ["White", "#ffffff", "Where the selection is, and the one button that goes on."],
  ["Volt", "#c6ff3a", "The mark, how far something played, what is on, what is new."],
];

const brand = () =>
  bar("", true) +
  el`<main class="sheet-page">
    <section><h1>The marks</h1>
      <div class="lockups">
        <div class="lockup">${icon("blit", 5)}<div class="brand">${mark("blit", 2.5)}<span>blit</span></div></div>
        <div class="lockup">${icon("blitfin", 5)}<div class="brand">${mark("blitfin", 2.5)}<span>blit<b>fin</b></span></div></div>
      </div>
      <p class="soft" style="max-width:38rem">A blit moves a block of picture to the screen. The block is the unit of both marks, a play triangle and a fin, and of what counts in the programs: steps, pages of the featured row, faces of users without a picture, and what is waited for.</p>
    </section>
    <section><h1>Colour</h1>
      <div class="swatches">${SWATCHES.map(([name, colour, use]) => `<div class="swatch"><i style="background:${colour}"></i><div><b>${name}</b><span class="quiet">${colour}</span><p class="soft">${use}</p></div></div>`)}</div>
    </section>
    <section><h1>Type</h1>
      <div class="specimen">
        <span class="quiet small">Titles: Archivo, narrow and heavy, as a poster sets them</span><div class="display">The Quiet Orbit</div>
        <span class="quiet small">A page's name</span><h1>Movies</h1>
        <span class="quiet small">A row's name</span><h2>Continue watching</h2>
        <span class="quiet small">What is read</span><p style="max-width:30rem">A lone surveyor, eleven months from home, hears a second voice on a channel that should be empty.</p>
        <span class="quiet small">Beside it</span><p class="quiet small num">2024 · 2h 14m · 29 min left</p>
      </div>
    </section>
    <section><h1>Parts</h1>
      <div class="parts">
        <button class="btn white" data-f>${sign("play")}Play</button><button class="btn glass" data-f style="background:var(--raised)">${sign("info")}More info</button>
        <button class="btn plain" data-f>Stay</button><button class="btn danger" data-f>Sign out</button>
        <button class="btn plain round" data-f>${sign("heart")}</button>
        <span class="chip">${sign("filter", 1.125)}Filter</span><span class="chip on">${sign("filter", 1.125)}Drama, unwatched</span>
        <span class="badge">4K</span><span class="badge">HDR</span><span class="new">NEW</span><span class="seen">${sign("check", 0.875)}</span><span class="count">5</span>
        ${toggle(true)}${toggle(false)}${steps(3)}<span class="pad">A</span><kbd>?</kbd>
        <div class="progress" style="width:10rem"><i style="width:42%"></i></div>
        <div class="loading">${mark("blit", 2.25)}</div>
      </div>
      <div class="panel" style="width:20.5rem">
        <div class="group">Playback</div>${row("skip", "Skip intros and credits", toggle(true))}${row("size", "Size", steps(3))}
        <div class="sep"></div>${row("leave", "Sign out", "", "danger")}
      </div>
    </section>
    <section><h1>Signs</h1><div class="signs">${Object.keys(SIGNS).map((name) => `<div>${sign(name, 1.5)}${name}</div>`)}</div></section>
  </main>`;

// ---- Which screen, and the mock's own way between them ----

const SCREENS = { home, library, item: about, search, settings, "blit-settings": (id, state) => settings(id, state, true), player, server, signin, code, who, blit, files, brand };
const INDEX = [
  ["Blitfin", null], ["home", "Home"], ["home?menu", "Home · the user's menu"], ["home?libraries", "Home · the libraries, in a narrow window"], ["home?keys", "Home · keys, asked for"], ["home?pad", "Home · a controller's line"],
  ["home?leave", "Home · signing out"], ["home?loading", "Home · waiting"], ["home?together", "Home · watch together"], ["home?group", "Home · in a group"], ["home?add", "Home · adding to what a group plays"], ["library", "A library"], ["library?menu", "A library · more"], ["library?filter", "A library · filter"],
  ["library?genre", "A library · genres"], ["library?sort", "A library · sort"], ["library?letter", "A library · letters"], ["library?narrowed", "A library · narrowed"],
  ["item/quiet-orbit", "A film's page"], ["item/harbor-lights", "A series' page"], ["search", "Search"], ["search?none", "Search · nothing found"], ["settings", "Settings"], ["settings?list", "Settings · all a row can be"], ["settings?pad", "Settings · a controller"], ["settings?subtitles", "Settings · subtitles"], ["settings?general", "Settings · general"],
  ["server", "Choose a server"], ["who", "Who is watching"], ["signin", "Sign in"], ["signin?board", "Sign in · a controller types"], ["code", "Sign in · by a code"], ["code?asking", "Sign in · a code asked for"],
  ["The player", null], ["player", "Playing"], ["player?paused", "Paused"], ["player?peek", "Seeking"], ["player?audio", "Audio"],
  ["player?subtitles", "Subtitles"], ["player?options", "Options"], ["player?quality", "Options · quality"], ["player?speed", "Options · speed"], ["player?look", "Options · subtitle appearance"], ["player?skip", "Skip intro"], ["player?next", "What is next"], ["player?group", "Watching together"],
  ["Blit", null], ["blit", "Start"], ["blit?held", "Start · a file held over it"], ["blit?pad", "Start · a controller"], ["files", "A folder"], ["blit-settings", "Settings"], ["blit-settings?general", "Settings · general"],
  ["The brand", null], ["brand", "Marks, colour, type, parts"],
];

function show() {
  const here = location.hash.slice(2) || "home";
  const [path, state = ""] = here.split("?");
  const [name, arg] = path.split("/");
  view.innerHTML =
    (SCREENS[name] ?? home)(arg, state) +
    el`<div class="mock"><button>Mock · screens · made-up titles and artwork</button><nav class="panel">${INDEX.map(([to, label]) =>
      label ? `<a href="#/${to}" class="${to === here ? "on" : ""}">${label}</a>` : `<div class="group">${to}</div>`)}</nav></div>`;
  view.querySelector(".mock > button").onclick = (event) => event.currentTarget.parentElement.classList.toggle("open");
  scrollTo(0, 0);
  // Where the selection starts: inside what is over the screen, if anything is.
  const scope = view.querySelector("[data-scope]") ?? view;
  scope.querySelector("[data-first]")?.focus({ preventScroll: true });
}

addEventListener("hashchange", show);
addEventListener("scroll", () => document.querySelector(".bar")?.classList.toggle("solid", scrollY > 40 || !document.querySelector(".hero, .item-top")));

// The arrows move the selection to the nearest thing that way, as a controller's stick does.
addEventListener("keydown", (event) => {
  const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
  const from = document.activeElement;
  if (event.key === "Escape") return history.back();
  if (!way || (from?.tagName === "INPUT" && way[1] === 0)) return;
  const scope = view.querySelector("[data-scope]") ?? view;
  const at = (node) => {
    const box = node.getBoundingClientRect();
    return [box.left + box.width / 2, box.top + box.height / 2, box];
  };
  const [x, y] = from?.matches?.("[data-f]") ? at(from) : [0, 0];
  let best = null, least = Infinity;
  for (const node of scope.querySelectorAll("[data-f]")) {
    if (node === from) continue;
    const [nx, ny, box] = at(node);
    if (!box.width) continue;
    const along = (nx - x) * way[0] + (ny - y) * way[1], across = Math.abs((nx - x) * way[1]) + Math.abs((ny - y) * way[0]);
    if (along <= 4) continue;
    const far = along + across * 3;
    if (far < least) [best, least] = [node, far];
  }
  if (best) {
    event.preventDefault();
    best.focus();
    best.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
  }
});

// The featured item changes by itself while nobody is on it.
setInterval(() => {
  if ((location.hash.slice(2) || "home") !== "home" || document.activeElement?.closest(".hero") === null) return;
  if (document.activeElement && !document.activeElement.closest(".hero")) return;
  featured = (featured + 1) % FEATURED.length;
  show();
}, 9000);

show();
