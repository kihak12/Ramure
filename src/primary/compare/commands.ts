// Commands of the Compare module offered in the palette (guidelines, 9.29).

import type { Command } from '../app/palette.svelte';
import { comparisons, MAX_TABS } from './compare.svelte';
import type { Side } from './ComparePane.svelte';

const NAME: Record<Side, string> = { left: 'left', right: 'right' };

export function compareCommands(): Command[] {
  const comparer = comparisons.active;
  const full = comparisons.full ? `${MAX_TABS} open` : undefined;
  const alone = comparisons.tabs.length < 2 ? 'one comparison' : undefined;
  // The comparisons, one per tab (guidelines, 9.29).
  const tabs: Command[] = [
    { id: 'compare-tab-new', group: 'Comparisons', icon: 'plus', title: 'New comparison', keywords: 'tab add open', disabled: !!full, hint: full, run: () => comparisons.open(), refused: () => comparisons.open() },
    { id: 'compare-tab-close', group: 'Comparisons', icon: 'x', title: 'Close comparison', keywords: 'tab', run: () => comparisons.close(comparer) },
    { id: 'compare-tab-next', group: 'Comparisons', icon: 'chevron', title: 'Next comparison', keywords: 'tab', disabled: !!alone, hint: alone, run: () => comparisons.cycle(1) },
    { id: 'compare-tab-prev', group: 'Comparisons', icon: 'chevron', title: 'Previous comparison', keywords: 'tab', disabled: !!alone, hint: alone, run: () => comparisons.cycle(-1) },
    { id: 'compare-tab-rename', group: 'Comparisons', icon: 'pencil', title: 'Rename comparison', keywords: 'tab name title', run: () => comparisons.startRename(comparer) },
    {
      id: 'compare-tab-reopen',
      group: 'Comparisons',
      icon: 'undo',
      title: 'Reopen closed comparison',
      keywords: 'tab restore undo',
      disabled: !comparisons.closed.length || !!full,
      hint: !comparisons.closed.length ? 'none closed' : full,
      run: () => comparisons.reopen(),
    },
  ];
  const count = comparer.comparison?.differences.length ?? 0;
  const none = count ? undefined : 'no difference';
  const neither = !!(comparer.formatReason('left') && comparer.formatReason('right'));
  const perSide = (side: Side): Command[] => {
    const empty = comparer.texts[side].empty;
    const reason = comparer.formatReason(side);
    return [
      {
        id: `compare-format-${side}`,
        group: 'Texts',
        icon: 'pencil',
        title: `Format ${NAME[side]} text`,
        keywords: 'json sql xml indent pretty print beautify',
        disabled: !!reason,
        hint: reason ? (empty ? 'nothing to format' : 'not JSON, SQL or XML') : undefined,
        detail: reason || undefined,
        run: () => comparer.format(side),
      },
      { id: `compare-paste-${side}`, group: 'Texts', icon: 'paste', title: `Paste in ${NAME[side]} text`, keywords: 'clipboard replace', run: () => void comparer.paste(side) },
      {
        id: `compare-copy-${side}`,
        group: 'Texts',
        icon: 'copy',
        title: `Copy ${NAME[side]} text`,
        keywords: 'clipboard',
        disabled: empty,
        hint: empty ? 'nothing to copy' : undefined,
        run: () => void comparer.copy(side),
      },
      {
        id: `compare-clear-${side}`,
        group: 'Texts',
        icon: 'trash',
        title: `Clear ${NAME[side]} text`,
        keywords: 'empty erase delete',
        disabled: empty,
        hint: empty ? 'nothing to clear' : undefined,
        run: () => comparer.clear(side),
      },
    ];
  };
  return [
    { id: 'compare-next', group: 'Texts', icon: 'down', title: 'Next difference', keywords: 'diff change F8', disabled: !count, hint: none, run: () => comparer.step(1) },
    { id: 'compare-prev', group: 'Texts', icon: 'up', title: 'Previous difference', keywords: 'diff change', disabled: !count, hint: none, run: () => comparer.step(-1) },
    // A difference copied from one text to the other, or all of them (guidelines, 9.29).
    ...(['right', 'left'] as const).map((to): Command => ({
      id: `compare-copy-difference-${to}`,
      group: 'Texts',
      icon: 'keep',
      title: `Copy difference to the ${to}`,
      keywords: 'apply take merge accept current',
      disabled: !!comparer.copyReason,
      hint: comparer.copyReason || undefined,
      run: () => void comparer.copyDifference(to, 'key'),
    })),
    ...(['right', 'left'] as const).map((to): Command => ({
      id: `compare-copy-all-${to}`,
      group: 'Texts',
      icon: 'keep',
      title: `Copy all differences to the ${to}`,
      keywords: 'apply take merge accept every',
      disabled: !count,
      hint: none,
      run: () => void comparer.copyAll(to),
    })),
    {
      id: 'compare-format-both',
      group: 'Texts',
      icon: 'pencil',
      title: 'Format both sides',
      keywords: 'json sql xml indent pretty print beautify',
      disabled: neither,
      hint: neither ? (comparer.texts.left.empty && comparer.texts.right.empty ? 'nothing to format' : 'not JSON, SQL or XML') : undefined,
      run: () => comparer.formatBoth(),
    },
    ...perSide('left'),
    ...perSide('right'),
    { id: 'compare-swap', group: 'Texts', icon: 'swap', title: 'Swap sides', keywords: 'exchange left right reverse', run: () => comparer.swap() },
    {
      id: 'compare-whitespace',
      group: 'Texts',
      icon: 'whitespace',
      title: comparer.options.whitespace ? 'Stop ignoring whitespace' : 'Ignore whitespace',
      keywords: 'spaces tabs indentation trailing blank option',
      run: () => comparer.toggle('whitespace'),
    },
    {
      id: 'compare-case',
      group: 'Texts',
      icon: 'case',
      title: comparer.options.case ? 'Stop ignoring case' : 'Ignore case',
      keywords: 'uppercase lowercase capitals letters option',
      run: () => comparer.toggle('case'),
    },
    ...tabs,
  ];
}
