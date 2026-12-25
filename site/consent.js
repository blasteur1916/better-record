// Microsoft Clarity: nothing is downloaded before the visitor says yes.
const box = document.querySelector("#consent");
const kept = "visit-measurement";
function measure() {
  window.clarity ??= function () {
    (window.clarity.q ??= []).push(arguments);
  };
  window.clarity("consentv2", { ad_Storage: "denied", analytics_Storage: "granted" });
  const script = document.createElement("script");
  script.async = true;
  script.src = `https://www.clarity.ms/tag/${box.dataset.id}`;
  document.head.append(script);
}
let answer = null;
try {
  answer = localStorage.getItem(kept);
} catch {
  // Storage is blocked: ask on each page, and measure nothing until then.
}
if (answer === "yes") measure();
else if (answer !== "no") {
  // On a phone the question would hide the first screen: wait for a scroll.
  if (matchMedia("(max-width:560px)").matches && scrollY < 200) {
    const ask = () => {
      if (scrollY < 200) return;
      removeEventListener("scroll", ask);
      box.hidden = false;
    };
    addEventListener("scroll", ask, { passive: true });
  } else box.hidden = false;
}
for (const button of box.querySelectorAll("button"))
  button.addEventListener("click", () => {
    const next = button.value;
    try {
      localStorage.setItem(kept, next);
    } catch {
      // The answer then holds for this page only.
    }
    box.hidden = true;
    if (next === "yes" && !window.clarity) measure();
    if (next === "no" && window.clarity) {
      window.clarity("consentv2", { ad_Storage: "denied", analytics_Storage: "denied" });
      location.reload();
    }
  });
document.querySelector("#consent-again").addEventListener("click", () => {
  box.hidden = false;
  box.querySelector("button").focus();
});
