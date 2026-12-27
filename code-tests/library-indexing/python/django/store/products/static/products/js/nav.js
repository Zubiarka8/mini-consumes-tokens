// Opens and closes Bootstrap's collapsed navbar without the Bootstrap JS bundle.
// Without JavaScript the html element keeps the no-js class and store.css shows the menu expanded.
document
  .querySelector(".navbar-toggler")
  ?.addEventListener("click", (event) => {
    const button = event.currentTarget;
    const open = button.getAttribute("aria-expanded") !== "true";
    button.setAttribute("aria-expanded", String(open));
    document
      .getElementById(button.getAttribute("aria-controls"))
      .classList.toggle("show", open);
  });
