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
    const $form = $input.closest("form");
    const $add = $form.find('button:not([type="button"])');
    const $badge = $("[data-stock-badge]");
    const slug = $input.closest("form").find('input[name="slug"]').val();
    if (!slug) return;
    let pending = false;
    const $status = $('<span class="ms-2" role="status"></span>');
    const $button = $(
      '<button type="button" class="btn btn-outline-secondary">Check stock now</button>',
    ).on("click", () => {
      // One request at a time, so a slower older answer can never overwrite a newer one.
      // aria-disabled keeps the button focusable for keyboard and screen reader users.
      if (pending) return;
      pending = true;
      $button.attr("aria-disabled", "true");
      $status.text("Checking stock\u2026");
      checkStock(slug)
        .done((level) => {
          const stock = level.stock;
          // Keep the cap, the Add button and the badge in step with what was just read.
          $input.data("max", stock);
          $add.prop("disabled", stock === 0);
          $badge
            .toggleClass("text-bg-danger", stock === 0)
            .toggleClass("text-bg-success", stock > 0)
            .text(stock === 0 ? "Out of stock" : `${stock} in stock`);
          const lowered = stock > 0 && Number($input.val()) > stock;
          if (lowered) $input.val(stock);
          $status.text(
            stock === 0
              ? "Out of stock right now."
              : lowered
                ? `Only ${stock} in stock right now. Quantity set to ${stock}.`
                : `${stock} in stock right now`,
          );
        })
        .fail(() =>
          $status.text(
            "Could not check stock. The count above is the last one shown.",
          ),
        )
        .always(() => {
          pending = false;
          $button.removeAttr("aria-disabled");
        });
    });
    $input
      .closest("form")
      .after($('<p class="mb-3">').append($button, $status));
  });
})(jQuery);
