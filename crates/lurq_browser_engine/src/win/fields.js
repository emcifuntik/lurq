// Runs in a world of its own in every document. A `<select>` and an input that has a picker open nothing by themselves:
// the app is asked in place of the browser.
(() => {
  if (globalThis.lurqGive) return;
  const PICKED = ['date', 'month', 'week', 'time', 'datetime-local', 'color'];
  const asked = new Map();
  let last = 0;
  let late = null;

  const kindOf = field => {
    if (field instanceof HTMLSelectElement) return field.multiple || field.size > 1 ? null : 'select';
    return field instanceof HTMLInputElement && PICKED.includes(field.type) ? field.type : null;
  };
  const fieldOf = event => event.composedPath().find(kindOf);
  const isFree = field => field.isConnected && !field.matches(':disabled') && !field.readOnly;

  const optionsOf = select => [...select.options].flatMap((option, number) => {
    if (option.hidden || getComputedStyle(option).display === 'none') return [];
    const group = option.closest('optgroup');
    const before = option.previousElementSibling ?? group?.previousElementSibling;
    return [{
      number,
      label: option.label.trim(),
      group: group?.label ?? null,
      enabled: !option.disabled && !group?.disabled,
      parted: before instanceof HTMLHRElement,
    }];
  });

  const ask = (field, on) => {
    if (!isFree(field)) return;
    const kind = kindOf(field);
    asked.clear();
    asked.set(++last, field);
    const said = { number: last, kind, on: on ?? null };
    if (kind === 'select') {
      Object.assign(said, { options: optionsOf(field), chosen: field.selectedIndex });
    } else {
      const { value, min, max, step } = field;
      const suggested = [...(field.list?.options ?? [])].map(option => option.value);
      Object.assign(said, { value, min, max, step, suggested, required: field.required });
    }
    tell(said);
  };
  const tell = said => {
    late = said;
    lurqLate();
  };

  // The app may begin to hear a moment after the page is there.
  globalThis.lurqLate = () => {
    if (late && globalThis.lurqAsk) {
      lurqAsk(JSON.stringify(late));
      late = null;
    }
  };
  // Where it is: a field that is not seen is opened by something that is, a button most often.
  let touched = null;
  for (const kind of ['mousedown', 'keydown']) {
    addEventListener(kind, event => {
      if (event.isTrusted) touched = event.composedPath()[0];
    }, true);
  }
  const isSeen = element => {
    const { width, height } = element.getBoundingClientRect();
    return width > 0 && height > 0;
  };
  globalThis.lurqPlace = number =>
    [asked.get(number), touched, document.body].find(at => at instanceof Element && at.isConnected && isSeen(at));
  globalThis.lurqGive = (number, value) => {
    if (offer?.number === number) return take(value);
    const field = asked.get(number);
    asked.delete(number);
    if (value === null || !field || !isFree(field)) return;
    const what = field instanceof HTMLSelectElement ? 'selectedIndex' : 'value';
    if (field[what] === value) return;
    field[what] = value;
    field.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    field.dispatchEvent(new Event('change', { bubbles: true }));
  };

  // The suggestions of a `<datalist>`. The browser shows them itself wherever a field has a list, so a field that is
  // typed in has none until it is left. The focus stays in it, and the keys of the list are read here.
  const TYPED = ['text', 'search', 'url', 'tel', 'email', 'number'];
  const lists = new Map();
  let offer = null;
  const hold = field => {
    if (field instanceof HTMLInputElement && TYPED.includes(field.type) && field.list && !lists.has(field)) {
      lists.set(field, { list: field.list, name: field.getAttribute('list') });
      field.removeAttribute('list');
    }
  };
  const release = field => {
    const held = lists.get(field);
    lists.delete(field);
    if (held && !field.hasAttribute('list')) field.setAttribute('list', held.name);
  };
  const hush = () => {
    if (offer) {
      offer = null;
      tell({ number: ++last, kind: 'suggest', options: [], active: null });
    }
  };
  const suggest = (field, active = null) => {
    const typed = field.value.trim().toLowerCase();
    const has = text => text.toLowerCase().includes(typed);
    const options = [...lists.get(field).list.options]
      .filter(({ value, label, disabled }) => value && !disabled && (has(value) || has(label)))
      .slice(0, 100)
      .map(({ value, label }) => ({ value, label: label === value ? null : label }));
    if (!isFree(field) || !options.length || (options.length === 1 && options[0].value === field.value)) return hush();
    offer = { number: ++last, field, options, active };
    asked.clear();
    asked.set(last, field);
    tell({ number: last, kind: 'suggest', options, active });
  };
  const take = number => {
    const { field, options } = offer;
    hush();
    if (number === null) return;
    field.value = options[number].value;
    field.dispatchEvent(new InputEvent('input', { bubbles: true, composed: true, inputType: 'insertReplacementText' }));
    field.dispatchEvent(new Event('change', { bubbles: true }));
  };
  const typedIn = event => event.isTrusted && lists.has(event.composedPath()[0]) && event.composedPath()[0];
  for (const kind of ['mousedown', 'focusin']) addEventListener(kind, event => hold(event.composedPath()[0]), true);
  addEventListener('focusout', event => {
    const field = event.composedPath()[0];
    if (offer?.field === field) hush();
    release(field);
  }, true);
  for (const kind of ['input', 'click']) {
    addEventListener(kind, event => {
      const field = typedIn(event);
      if (field) suggest(field);
    }, true);
  }
  addEventListener('keydown', event => {
    const field = !event.isComposing && typedIn(event);
    if (!field) return;
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (by && !offer) {
      after(event, () => suggest(field, by > 0 ? 0 : null));
    } else if (by) {
      const { length } = offer.options;
      const from = offer.active ?? (by > 0 ? -1 : length);
      after(event, () => suggest(field, (from + by + length) % length));
    } else if (offer && event.key === 'Escape') {
      after(event, hush);
    } else if (offer && event.key === 'Enter' && offer.active !== null) {
      after(event, () => take(offer.active));
    }
  }, true);

  // After whatever the page itself does with the event, for it may draw a list of its own and prevent the browser's.
  const after = (event, does) => {
    const over = new AbortController();
    const decide = () => {
      over.abort();
      if (!event.defaultPrevented) {
        event.preventDefault();
        does();
      }
    };
    for (const node of event.composedPath()) {
      node.addEventListener(event.type, () => {
        if (event.cancelBubble || node === window) decide();
      }, { signal: over.signal });
    }
  };

  addEventListener('mousedown', event => {
    const field = event.isTrusted && event.button === 0 && fieldOf(event);
    if (field && kindOf(field) === 'select') {
      after(event, () => {
        field.focus({ preventScroll: true });
        ask(field);
      });
    }
  }, true);

  addEventListener('click', event => {
    const field = fieldOf(event);
    if (!field || kindOf(field) === 'select') return;
    if (field.type === 'color') {
      if (event.isTrusted || navigator.userActivation.isActive) after(event, () => ask(field));
    } else if (event.isTrusted) {
      // Only its little calendar opens anything, and where that is, only the browser knows.
      const box = field.getBoundingClientRect();
      const on = event.detail === 0 ? null : [event.clientX - box.left, event.clientY - box.top];
      after(event, () => ask(field, on));
    }
  }, true);

  const opens = ({ key, altKey, ctrlKey, metaKey, shiftKey }) =>
    (altKey && !ctrlKey && !metaKey && (key === 'ArrowDown' || key === 'ArrowUp')) ||
    (key === 'F4' && !altKey && !ctrlKey && !metaKey && !shiftKey);
  addEventListener('keydown', event => {
    const field = event.isTrusted && opens(event) && fieldOf(event);
    if (field && field.type !== 'color') after(event, () => ask(field));
  }, true);
  addEventListener('keypress', event => {
    const field = event.isTrusted && event.key === ' ' && fieldOf(event);
    if (field && kindOf(field) === 'select') after(event, () => ask(field));
  }, true);

  addEventListener('lurqshowpicker', event => {
    const field = fieldOf(event);
    if (field && navigator.userActivation.isActive) {
      event.stopImmediatePropagation();
      ask(field);
    }
  }, true);
})();
