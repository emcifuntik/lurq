// Runs in the page's own world: `showPicker()` is the one way to a picker that is no event.
(() => {
  const refuse = (name, why) => {
    throw new DOMException(`Failed to execute 'showPicker': ${why}`, name);
  };
  const PICKED = ['date', 'month', 'week', 'time', 'datetime-local', 'color'];
  const is = field =>
    field instanceof HTMLSelectElement ? !field.multiple && field.size <= 1 : PICKED.includes(field.type);
  for (const { prototype } of [HTMLSelectElement, HTMLInputElement]) {
    const native = prototype.showPicker;
    if (!native) continue;
    prototype.showPicker = {
      showPicker() {
        if (!(this instanceof Element) || !is(this)) return native.call(this);
        if (this.matches(':disabled') || this.readOnly) refuse('InvalidStateError', 'the element is not mutable.');
        if (!navigator.userActivation.isActive) refuse('NotAllowedError', 'it needs a gesture of the user.');
        this.dispatchEvent(new Event('lurqshowpicker', { composed: true }));
      },
    }.showPicker;
  }
})();
