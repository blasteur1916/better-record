// Writes the site to site/dist. No dependency: `node site/build.mjs`.
//   SITE_URL        where it will be served, for search engines and link previews
//   SITE_PUBLISHED  set to 1 once the repository and a release are public:
//                   until then the page says "coming soon" and has no dead link
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { languages } from "./texts.mjs";

const here = fileURLToPath(new URL(".", import.meta.url));
const out = `${here}dist/`;
const site = (process.env.SITE_URL ?? "https://blasteur1916.github.io/better-record").replace(/\/$/, "");
const published = process.env.SITE_PUBLISHED === "1";
const repository = "https://github.com/blasteur1916/better-record";

const read = (name) => readFileSync(here + name, "utf8");
const icons = JSON.parse(read("icons.json"));
const escapes = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
// Curly apostrophes, and no line break before the French "?" and ":".
const t = (text) => text.replace(/'/g, "\u2019").replace(/ (?=[:?!;])/g, "\u00a0").replace(/[&<>"]/g, (c) => escapes[c]);
const icon = (name, size = 24) =>
  `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="currentColor" fill-rule="evenodd" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${icons[name]}</svg>`;
const logo = (size) => `<svg class="logo" width="${size}" height="${size}" viewBox="0 0 1 1" aria-hidden="true">${icons.logo.replaceAll("brand", `brand${size}`)}</svg>`;

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

/** Copies a file under a name that changes with its content, so it can be cached for good. */
const files = {};
function asset(path) {
  const hash = createHash("sha256").update(readFileSync(here + path)).digest("hex").slice(0, 8);
  const name = path.replace(/^.*\//, "").replace(/(\.\w+)$/, `-${hash}$1`);
  mkdirSync(`${out}assets`, { recursive: true });
  cpSync(here + path, `${out}assets/${name}`);
  files[path] = `assets/${name}`;
}
["fonts/dm-sans.woff2", "media/share.jpg", "media/icon.png", "media/editor.webp"].forEach(asset);
for (const name of ["hero", "raw", "lens", "tall"]) asset(`media/${name}.mp4`);
for (const name of ["hero", "lens", "tall"]) asset(`media/${name}.webp`);

const css = read("style.css").replace(/\/\*.*?\*\//gs, "").replace(/\s*\n\s*/g, "");
const js = read("page.js").replace(/^\s*\/\/.*\n/gm, "");
const json = (data) => `<script type="application/ld+json">${JSON.stringify(data).replace(/</g, "\\u003c")}</script>`;

function page(x) {
  const up = x.path ? "../" : "";
  const at = (path) => up + files[path];
  const url = `${site}/${x.path}`;
  const other = languages.find((l) => l !== x);
  const toOther = `${up}${other.path}` || "./";

  const video = (name, label, w, h, extra = "", poster = true) =>
    `<video${extra} src="${at(`media/${name}.mp4`)}"${poster ? ` poster="${at(`media/${name}.webp`)}"` : ""} width="${w}" height="${h}" aria-label="${t(label)}" muted loop playsinline controls preload="none"></video>`;
  const hold = `<button class="hold" type="button" data-play="${t(x.play)}" data-pause="${t(x.pause)}" aria-label="${t(x.pause)}"><span class="a">${icon("pause", 20)}</span><span class="b">${icon("play", 20)}</span></button>`;
  const points = (list) => `<ul class="points">${list.map((p) => `<li>${t(p)}</li>`).join("")}</ul>`;
  const words = (s) => `<div class="words show"><h2>${t(s.title)}</h2><p class="lead">${t(s.text)}</p>${points(s.points)}</div>`;
  const get = published
    ? `<a class="button" href="${repository}/releases/latest">${icon("arrowDown", 20)}<span data-windows="${t(x.get.windows)}" data-linux="${t(x.get.linux)}">${t(x.get.any)}</span></a>`
    : `<span class="button still">${t(x.get.soon)}</span>`;

  const app = {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: "Better Record",
    description: x.description,
    url,
    image: `${site}/${files["media/share.jpg"]}`,
    screenshot: `${site}/${files["media/editor.webp"]}`,
    applicationCategory: "MultimediaApplication",
    operatingSystem: "Windows 10, Windows 11, Linux",
    inLanguage: ["en", "fr", "es", "de", "pt", "it"],
    license: "https://opensource.org/license/mit",
    isAccessibleForFree: true,
    offers: { "@type": "Offer", price: "0", priceCurrency: "EUR" },
  };
  const faq = {
    "@context": "https://schema.org",
    "@type": "FAQPage",
    inLanguage: x.lang,
    mainEntity: x.questions.items.map(([q, a]) => ({ "@type": "Question", name: q, acceptedAnswer: { "@type": "Answer", text: a } })),
  };

  return `<!doctype html>
<html lang="${x.lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${t(x.title)}</title>
<meta name="description" content="${t(x.description)}">
<link rel="canonical" href="${url}">
${languages.map((l) => `<link rel="alternate" hreflang="${l.lang}" href="${site}/${l.path}">`).join("\n")}
<link rel="alternate" hreflang="x-default" href="${site}/">
<meta name="theme-color" content="#0a0a0a">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Better Record">
<meta property="og:title" content="${t(x.title)}">
<meta property="og:description" content="${t(x.description)}">
<meta property="og:url" content="${url}">
<meta property="og:locale" content="${x.locale}">
<meta property="og:locale:alternate" content="${other.locale}">
<meta property="og:image" content="${site}/${files["media/share.jpg"]}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="${t(x.hero.title)}">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" type="image/png" href="${at("media/icon.png")}">
<link rel="apple-touch-icon" href="${at("media/icon.png")}">
<link rel="preload" as="font" type="font/woff2" href="${at("fonts/dm-sans.woff2")}" crossorigin>
<link rel="preload" as="image" href="${at("media/hero.webp")}" fetchpriority="high">
<style>${css.replace("FONT", at("fonts/dm-sans.woff2"))}</style>
${json(app)}
${json(faq)}
</head>
<body>
<a class="skip" href="#main">${t(x.skip)}</a>
<header class="nav"><nav aria-label="${t(x.nav.label)}">
<a class="brand" href="#main">${logo(34)}<span>Better Record</span></a>
<a class="part" href="#features">${t(x.nav.features)}</a>
<a class="part" href="#systems">${t(x.nav.systems)}</a>
<a class="part" href="#questions">${t(x.nav.questions)}</a>
<a href="${toOther}" lang="${other.lang}" hreflang="${other.lang}" aria-label="${x.other.short}, ${x.other.name}">${x.other.short}</a>
<a class="go" href="#download">${t(x.nav.download)}</a>
</nav></header>
<main id="main">
<div class="hero wrap">
<h1>${t(x.hero.title)}</h1>
<p class="lead">${t(x.hero.text)}</p>
<div class="actions">${get}<a class="button${published ? " quiet" : ""}" href="#features">${t(x.hero.see)}</a></div>
<p class="note">${t(x.hero.note)}</p>
<div class="stage">
<div class="film wide compare">${video("hero", x.hero.video, 1600, 900)}${video("raw", x.hero.raw, 1600, 900, ' class="raw"', false)}${hold}</div>
<div class="switch" role="group" aria-label="${t(x.hero.compare)}"><button type="button" aria-pressed="false">${t(x.hero.raw)}</button><button type="button" aria-pressed="true">${t(x.hero.done)}</button></div>
<p class="note">${t(x.hero.caption)}</p>
</div>
</div>
<section id="features" class="wrap row">${words(x.zoom)}<div class="film wide show">${video("lens", x.zoom.video, 1120, 630)}${hold}</div></section>
<section class="wrap row flip">${words(x.tall)}<div class="easel show"><div class="film">${video("tall", x.tall.video, 540, 960)}${hold}</div></div></section>
<section class="wrap"><div class="head center show"><h2>${t(x.editor.title)}</h2><p class="lead">${t(x.editor.text)}</p></div><img class="shot show" src="${at("media/editor.webp")}" width="1440" height="900" loading="lazy" decoding="async" alt="${t(x.editor.image)}"></section>
<section class="wrap"><div class="head show"><h2>${t(x.more.title)}</h2></div><ul class="grid">${x.more.items.map(([i, title, text]) => `<li class="show">${icon(i, 34)}<h3>${t(title)}</h3><p>${t(text)}</p></li>`).join("")}</ul></section>
<div class="wrap home show"><div><h2>${t(x.privacy.title)}</h2><p class="lead">${t(x.privacy.text)}</p></div><ul>${x.privacy.items.map((i) => `<li>${icon("check", 20)}${t(i)}</li>`).join("")}</ul></div>
<section id="systems" class="wrap"><div class="head"><h2>${t(x.systems.title)}</h2><p class="lead">${t(x.systems.text)}</p></div>
<div class="scroll" tabindex="0" role="region" aria-label="${t(x.systems.title)}"><table><thead><tr><th scope="col">${t(x.systems.feature)}</th>${x.systems.head.map((h) => `<th scope="col">${t(h)}</th>`).join("")}</tr></thead><tbody>${x.systems.rows.map(([name, ...cells]) => `<tr><th scope="row">${t(name)}</th>${cells.map((c, i) => `<td data-on="${["Windows", "Linux", "macOS"][i]}">${t(c)}</td>`).join("")}</tr>`).join("")}</tbody></table></div>
<p class="note">${t(x.systems.note)}</p></section>
<section id="questions" class="wrap faq"><h2>${t(x.questions.title)}</h2><div>${x.questions.items.map(([q, a]) => `<details><summary>${t(q)}${icon("chevron", 20)}</summary><p>${t(a)}</p></details>`).join("")}</div></section>
<section id="download" class="wrap end">${logo(84)}<h2>${t(x.end.title)}</h2><p class="lead">${t(published ? x.end.text : x.end.soon)}</p><div class="actions">${get}${published ? `<a class="button quiet" href="${repository}">${t(x.get.code)}</a>` : ""}</div></section>
</main>
<footer><div class="wrap"><span>Better Record. ${t(x.footer.line)}</span>${published ? `<a href="${repository}">${t(x.footer.code)}</a><a href="${repository}/issues">${t(x.footer.issues)}</a>` : ""}<span>${t(x.footer.licence)}</span><a href="${toOther}" lang="${other.lang}" hreflang="${other.lang}">${x.other.name}</a></div></footer>
<script type="module">${js}</script>
</body>
</html>
`;
}

for (const language of languages) {
  mkdirSync(out + language.path, { recursive: true });
  writeFileSync(`${out}${language.path}index.html`, page(language));
}
const links = languages.map((l) => `<xhtml:link rel="alternate" hreflang="${l.lang}" href="${site}/${l.path}"/>`).join("");
writeFileSync(
  `${out}sitemap.xml`,
  `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">${languages.map((l) => `<url><loc>${site}/${l.path}</loc>${links}</url>`).join("")}</urlset>\n`,
);
writeFileSync(`${out}robots.txt`, `User-agent: *\nAllow: /\n\nSitemap: ${site}/sitemap.xml\n`);
console.log(`${out}: ${published ? "published" : "coming soon"}, for ${site}/`);
