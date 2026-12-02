import $ from "jquery";

function refresh() {
  $.ajax({ url: "/api/widgets", method: "GET" });
  $("#status").text("ok");
}

$(document).ready(function init() {
  $("#reload").on("click", refresh);
});
