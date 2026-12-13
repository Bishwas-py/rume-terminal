import { Compartment, EditorSelection, EditorState, type Text } from '@codemirror/state';
import { EditorView, drawSelection, keymap, lineNumbers } from '@codemirror/view';
import { defaultKeymap, history, historyKeymap, selectAll } from '@codemirror/commands';
import { HighlightStyle, LanguageDescription, syntaxHighlighting } from '@codemirror/language';
import { languages } from '@codemirror/language-data';
import { SearchCursor } from '@codemirror/search';
import { tags as t } from '@lezer/highlight';

export function nextMatch(state: EditorState, query: string, back: boolean) {
  if (!query) return null;
  const cursor = (from: number, to: number) => new SearchCursor(state.doc, query.toLowerCase(), from, to, (s) => s.toLowerCase());
  const first = (from: number, to: number) => {
    const c = cursor(from, to);
    return c.next().done ? null : { from: c.value.from, to: c.value.to };
  };
  const last = (from: number, to: number) => {
    let found: { from: number; to: number } | null = null;
    for (const c = cursor(from, to); !c.next().done; ) found = { from: c.value.from, to: c.value.to };
    return found;
  };
  const { from, to } = state.selection.main;
  const end = state.doc.length;
  return back ? (last(0, from) ?? last(0, end)) : (first(to, end) ?? first(0, end));
}

export function selectAllIn(el: Element | null) {
  const host = el?.closest<HTMLElement>('.cm-editor');
  const view = host && EditorView.findFromDOM(host);
  return !!view && selectAll(view);
}

export function indentUnitFor(doc: Text) {
  for (const line of doc.iterLines()) if (line.startsWith('\t')) return '\t';
  return '  ';
}

const look = EditorView.theme({
  '&': { height: '100%', fontSize: 'inherit', color: 'var(--text)', backgroundColor: 'transparent' },
  '&.cm-focused': { outline: 'none' },
  '.cm-scroller': { fontFamily: 'inherit', lineHeight: '1.5' },
  '.cm-content': { caretColor: 'var(--text)', padding: '6px 0' },
  '.cm-line': { padding: '0 12px' },
  '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--text)' },
  '.cm-gutters': {
    color: 'var(--dim)', border: 'none', borderRight: '1px solid var(--line)',
    backgroundColor: 'color-mix(in srgb, var(--term-bg) 60%, transparent)', backdropFilter: 'blur(10px)',
  },
  '.cm-lineNumbers .cm-gutterElement': { padding: '0 12px 0 6px' },
  '.cm-selectionBackground, &.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-content ::selection': {
    backgroundColor: 'color-mix(in srgb, var(--term-sel, var(--sel)) 45%, transparent)',
  },
});

const colors = HighlightStyle.define([
  { tag: [t.keyword, t.controlKeyword, t.moduleKeyword, t.operatorKeyword, t.definitionKeyword], color: 'var(--syn-key)' },
  { tag: [t.string, t.special(t.string), t.regexp, t.escape], color: 'var(--syn-str)' },
  { tag: [t.comment, t.meta], color: 'var(--dim)', fontStyle: 'italic' },
  { tag: [t.number, t.bool, t.null, t.atom], color: 'var(--syn-num)' },
  { tag: [t.function(t.variableName), t.function(t.propertyName), t.function(t.definition(t.variableName))], color: 'var(--syn-fn)' },
  { tag: t.heading, color: 'var(--syn-fn)', fontWeight: '600' },
  { tag: [t.tagName, t.angleBracket], color: 'var(--syn-tag)' },
  { tag: [t.typeName, t.className, t.namespace, t.self], color: 'var(--syn-type)' },
  { tag: [t.propertyName, t.attributeName, t.labelName], color: 'var(--syn-prop)' },
  { tag: t.link, textDecoration: 'underline' },
  { tag: t.strong, fontWeight: '600' },
  { tag: t.emphasis, fontStyle: 'italic' },
]);

const indentWithTab = (view: EditorView) => {
  view.dispatch(view.state.replaceSelection(indentUnitFor(view.state.doc)));
  return true;
};

export function createEditor(parent: HTMLElement, doc: string, path: string, on: { change: () => void; save: () => void }) {
  const language = new Compartment();
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc,
      selection: EditorSelection.cursor(0),
      extensions: [
        lineNumbers(),
        history(),
        drawSelection(),
        EditorState.tabSize.of(4),
        EditorView.contentAttributes.of({ spellcheck: 'false', autocorrect: 'off', autocapitalize: 'off' }),
        keymap.of([{ key: 'Mod-s', run: () => (on.save(), true) }, { key: 'Tab', run: indentWithTab }, ...historyKeymap, ...defaultKeymap]),
        syntaxHighlighting(colors),
        look,
        language.of([]),
        EditorView.updateListener.of((u) => u.docChanged && on.change()),
      ],
    }),
  });
  LanguageDescription.matchFilename(languages, path.split('/').pop() ?? '')
    ?.load()
    .then((support) => view.dispatch({ effects: language.reconfigure(support) }))
    .catch(() => {});
  return view;
}
