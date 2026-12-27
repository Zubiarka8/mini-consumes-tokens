import $ from 'jquery';

$.fn.extend({
  highlight(color = '#ffef9f') {
    return this.css('background-color', color);
  },
});
