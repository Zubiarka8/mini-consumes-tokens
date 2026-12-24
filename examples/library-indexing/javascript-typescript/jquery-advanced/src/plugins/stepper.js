import $ from 'jquery';
import { clamp } from '../ui/format.js';

// A plugin with public defaults, as in the jQuery plugin guide.
$.fn.stepper = function (options) {
  const settings = $.extend({}, $.fn.stepper.defaults, options);
  return this.each(function () {
    const $input = $(this);
    $input.on('wheel', (event) => {
      const next = Number($input.val()) + (event.originalEvent.deltaY < 0 ? settings.step : -settings.step);
      $input.val(clamp(next, settings.min, settings.max)).trigger('change');
    });
  });
};

$.fn.stepper.defaults = { step: 1, min: 0, max: 99 };
