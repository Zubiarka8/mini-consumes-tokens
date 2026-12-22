// Adds a "Check stock now" button to the product page. Without JavaScript the page keeps the
// stock shown when it loaded, and adding to the cart is still validated by the server.
(function ($) {
  function checkStock(slug) {
    return $.getJSON(`/stock/${encodeURIComponent(slug)}`);
  }

  $(function () {
    const $input = $(
      'form[action="/cart/add"] input[name="quantity"][data-max]',
    );
    const slug = $input.closest("form").find('input[name="slug"]').val();
    if (!slug) return;
    const $status = $('<span class="ms-2" role="status"></span>');
    const $button = $(
      '<button type="button" class="btn btn-outline-secondary">Check stock now</button>',
    ).on("click", () => {
      checkStock(slug)
        .done((level) => {
          // Keep the quantity buttons' cap in step with what was just read.
          $input.data("max", level.stock);
          $status.text(`${level.stock} in stock right now`);
        })
        .fail(() =>
          $status.text(
            "Could not check stock. The count above is from when the page loaded.",
          ),
        );
    });
    $input
      .closest("form")
      .after($('<p class="mb-3">').append($button, $status));
  });
})(jQuery);
