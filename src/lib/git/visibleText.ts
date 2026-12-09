import { ViewPlugin, type EditorView, type ViewUpdate } from '@codemirror/view';

/**
 * Gives the editor the place of its text in view, beside the gutters: `--text-left`, the width of
 * the gutters, and `--text-width`, the width of the text that shows. A row drawn across the text,
 * the header of a conflict in a side or its band in the result, takes them to stay in view: its
 * text is as wide as the longest line, which may run past the view, and it scrolls sideways
 * (guidelines, 9.26).
 */
export const visibleText = ViewPlugin.fromClass(
  class {
    readonly view: EditorView;
    readonly observer: ResizeObserver;
    constructor(view: EditorView) {
      this.view = view;
      this.observer = new ResizeObserver(() => this.measure());
      this.observer.observe(view.scrollDOM);
      this.measure();
    }
    update(update: ViewUpdate) {
      // The gutters widen with the number of lines.
      if (update.geometryChanged || update.docChanged) this.measure();
    }
    measure() {
      this.view.requestMeasure({
        key: this,
        read: (view) => {
          const gutters = view.scrollDOM.querySelector<HTMLElement>('.cm-gutters');
          const left = gutters?.offsetWidth ?? 0;
          return { left, width: Math.max(0, view.scrollDOM.clientWidth - left) };
        },
        write: ({ left, width }, view) => {
          view.dom.style.setProperty('--text-left', `${left}px`);
          view.dom.style.setProperty('--text-width', `${width}px`);
        },
      });
    }
    destroy() {
      this.observer.disconnect();
    }
  },
);
