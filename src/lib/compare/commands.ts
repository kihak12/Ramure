// Commands of the Compare module offered in the palette (guidelines, 9.29).

import type { Command } from '../ui/palette.svelte';
import { comparer } from './compare.svelte';
import type { Side } from './ComparePane.svelte';

const NAME: Record<Side, string> = { left: 'left', right: 'right' };

export function compareCommands(): Command[] {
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
        keywords: 'json indent pretty print beautify',
        disabled: !!reason,
        hint: reason ? (empty ? 'nothing to format' : 'not JSON') : undefined,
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
    {
      id: 'compare-format-both',
      group: 'Texts',
      icon: 'pencil',
      title: 'Format both sides',
      keywords: 'json indent pretty print beautify',
      disabled: neither,
      hint: neither ? 'not JSON' : undefined,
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
  ];
}
