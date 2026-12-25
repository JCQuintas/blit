// A made-up library for the mock. No title, person or server here is real.

const LIBRARY = [
  { id: "quiet-orbit", title: "The Quiet Orbit", kind: "movie", year: 2024, mins: 134, rated: "PG-13", score: 8.1, genres: ["Sci-Fi", "Drama"], tags: ["4K", "HDR", "5.1"], motif: "orbit", p: ["#05060f", "#141b3c", "#f2c57c", "#8fb8ff", "#1b2a6b"], about: "A lone surveyor, eleven months from home, hears a second voice on a channel that should be empty.", progress: 0.38 },
  { id: "midnight-arcade", title: "Midnight Arcade", kind: "movie", year: 2025, mins: 109, rated: "PG-13", score: 7.6, genres: ["Sci-Fi", "Action"], tags: ["4K", "HDR", "Atmos"], motif: "grid", p: ["#120a2a", "#2a0f4a", "#ff5fa2", "#3de1ff", "#0a0618"], about: "The high score on a forgotten cabinet is a phone number. Somebody answers.", fresh: true },
  { id: "northbound", title: "Northbound", kind: "movie", year: 2023, mins: 112, rated: "R", score: 7.4, genres: ["Thriller"], tags: ["4K", "5.1"], motif: "peaks", p: ["#0b1d33", "#4f7fa8", "#f3f6fb", "#2c4a6b", "#0a1422"], about: "The last train of the season leaves a mining town with one passenger too many." },
  { id: "paper-lanterns", title: "Paper Lanterns", kind: "movie", year: 2022, mins: 101, rated: "PG", score: 7.9, genres: ["Drama", "Family"], tags: ["HD"], motif: "sun", p: ["#ff9a5a", "#ffd9a0", "#fff1c9", "#c2503d", "#5b1f2a"], about: "Two sisters reopen their grandmother's lantern shop for one last festival.", watched: true },
  { id: "salt-and-ember", title: "Salt & Ember", kind: "movie", year: 2021, mins: 118, rated: "PG-13", score: 6.9, genres: ["Romance"], tags: ["4K"], motif: "waves", p: ["#1b3a4b", "#f2a65a", "#ffe2b0", "#2f6f7e", "#0d2530"], about: "A lighthouse keeper and a storm chaser share one coastline and very different forecasts.", progress: 0.71 },
  { id: "low-tide-motel", title: "Low Tide Motel", kind: "movie", year: 2019, mins: 96, rated: "R", score: 7.2, genres: ["Crime", "Mystery"], tags: ["HD", "5.1"], motif: "beams", p: ["#0e0f14", "#262a36", "#f5d76e", "#3b4254", "#08090c"], about: "Room nine has been paid for in cash, every night, for eleven years." },
  { id: "glasshouse", title: "Glasshouse", kind: "movie", year: 2020, mins: 107, rated: "PG-13", score: 7.0, genres: ["Mystery"], tags: ["4K", "HDR"], motif: "panes", p: ["#0d2b22", "#1f5c44", "#c9f2a6", "#3f9c6d", "#07130f"], about: "A botanist inherits a conservatory and the experiment still growing inside it." },
  { id: "kilometer-zero", title: "Kilometer Zero", kind: "movie", year: 2018, mins: 124, rated: "PG-13", score: 7.7, genres: ["Adventure", "Comedy"], tags: ["HD"], motif: "road", p: ["#f7b267", "#f79d65", "#fff3d6", "#d1603d", "#3d1c2e"], about: "Three strangers, one borrowed van, and a map that starts where the road ends.", watched: true },
  { id: "harvest-moon-radio", title: "Harvest Moon Radio", kind: "movie", year: 2017, mins: 99, rated: "PG", score: 8.0, genres: ["Drama", "Music"], tags: ["HD"], motif: "field", p: ["#1c1530", "#6a3d5a", "#ffd27d", "#e08e5a", "#120d1f"], about: "A night-shift DJ keeps a farming valley awake through its last harvest." },
  { id: "signal-lost", title: "Signal Lost", kind: "movie", year: 2024, mins: 92, rated: "R", score: 6.6, genres: ["Horror"], tags: ["4K", "Atmos"], motif: "bars", p: ["#0c0607", "#2b0a0d", "#ff4b3e", "#8a1c1c", "#f2e9e4"], about: "A storm knocks out every channel but one, and it is broadcasting from inside the house.", fresh: true },
  { id: "second-wind", title: "Second Wind", kind: "movie", year: 2016, mins: 116, rated: "PG", score: 7.1, genres: ["Sport", "Drama"], tags: ["HD"], motif: "arcs", p: ["#f4f1de", "#e07a5f", "#3d405b", "#81b29a", "#f2cc8f"], about: "A retired sprinter coaches the slowest relay team in the county." },
  { id: "the-cartographer", title: "The Cartographer", kind: "movie", year: 2015, mins: 141, rated: "PG-13", score: 8.3, genres: ["Adventure"], tags: ["4K", "HDR", "5.1"], motif: "peaks", p: ["#2b1b0e", "#c98b4a", "#fbe6b8", "#7a4a25", "#1a0f07"], about: "A mapmaker is hired to draw a valley that every earlier map leaves blank." },
  { id: "harbor-lights", title: "Harbor Lights", kind: "show", year: 2021, seasons: 3, rated: "TV-14", score: 8.4, genres: ["Drama"], tags: ["4K", "5.1"], motif: "city", p: ["#16213e", "#e94560", "#ffd6a5", "#0f3460", "#0a0f1f"], about: "A ferry town's night shift: pilots, bakers, and the people who never go home.", unplayed: 5 },
  { id: "the-long-division", title: "The Long Division", kind: "show", year: 2023, seasons: 2, rated: "TV-PG", score: 7.8, genres: ["Comedy"], tags: ["HD"], motif: "arcs", p: ["#fdf0d5", "#c1121f", "#003049", "#669bbc", "#780000"], about: "A maths teacher and her class of nine retake the year together.", unplayed: 12, fresh: true },
  { id: "static", title: "Static", kind: "show", year: 2022, seasons: 1, rated: "TV-MA", score: 7.5, genres: ["Sci-Fi", "Mystery"], tags: ["4K", "HDR"], motif: "bars", p: ["#101418", "#1f2a33", "#7df9ff", "#3a506b", "#0b0f12"], about: "Every television in a seaside town turns itself on at 3:14." },
  { id: "field-notes", title: "Field Notes", kind: "show", year: 2020, seasons: 4, rated: "TV-G", score: 8.6, genres: ["Documentary"], tags: ["4K"], motif: "waves", p: ["#283618", "#606c38", "#fefae0", "#dda15e", "#1b2410"], about: "One square kilometre of marsh, watched for a year.", unplayed: 2 },
];

const EPISODES = [
  { n: 1, title: "The Six O'Clock Boat", mins: 52, about: "A new pilot takes the first crossing of the season and the harbour's oldest argument comes aboard.", watched: true },
  { n: 2, title: "Bread Before Light", mins: 48, about: "The bakery loses its oven. The night shift finds out who owes whom.", watched: true },
  { n: 3, title: "Fog Signal", mins: 55, about: "With the horn broken, the crossing is run by voice.", watched: true },
  { n: 4, title: "A Quiet Tide", mins: 51, about: "Somebody has been leaving the lamps lit on the closed pier.", progress: 0.42 },
  { n: 5, title: "Night Ferry", mins: 49, about: "The last boat waits for a passenger nobody will name." },
  { n: 6, title: "Slack Water", mins: 58, about: "The season ends where it began, one berth short." },
];

const USERS = ["Marta", "Jonas", "Ines", "Guest"];
const SERVER = { name: "Attic", address: "192.168.1.20:8096", version: "12.4" };
const LIBRARIES = ["Movies", "Shows", "Collections", "Playlists"];
const GENRES = ["Action", "Adventure", "Comedy", "Crime", "Documentary", "Drama", "Family", "Horror", "Music", "Mystery", "Romance", "Sci-Fi", "Sport", "Thriller"];
const FILES = [
  { name: "Holidays", folder: true, note: "14 items" },
  { name: "Recordings", folder: true, note: "3 items" },
  { name: "The Quiet Orbit (2024).mkv", note: "2 h 14 min · 18.2 GB" },
  { name: "Northbound (2023).mkv", note: "1 h 52 min · 9.6 GB" },
  { name: "Paper Lanterns (2022).mp4", note: "1 h 41 min · 4.1 GB" },
  { name: "harbor-lights-s02e04.mkv", note: "51 min · 2.3 GB" },
  { name: "Salt & Ember (2021).mkv", note: "1 h 58 min · 11.0 GB" },
];

const item = (id) => LIBRARY.find((entry) => entry.id === id) ?? LIBRARY[0];
const length = (mins) => (mins >= 60 ? `${Math.floor(mins / 60)}h ${mins % 60}m` : `${mins}m`);
