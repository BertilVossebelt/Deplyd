// Opening a menu section closes the other sections, so at most one is open.
const SECTION_TOGGLE = ".md-nav--primary > .md-nav__list > .md-nav__item > .md-nav__toggle";

document.addEventListener("change", (event) => {
  const opened = event.target;
  if (!opened.matches(SECTION_TOGGLE) || !opened.checked) return;

  for (const toggle of document.querySelectorAll(SECTION_TOGGLE)) {
    if (toggle === opened) continue;
    toggle.checked = false;
    toggle.indeterminate = false;
    toggle.classList.remove("md-toggle--indeterminate");
  }
});
