import { useEffect, useLayoutEffect, useRef } from 'react';
import type { ReactNode } from 'react';

export type PopupAnchor = { x: number; y: number; trigger: HTMLElement };

export function ProcessPopup({ anchor, label, close, children }: {
  anchor: PopupAnchor;
  label: string;
  close: (restoreFocus: boolean) => void;
  children: ReactNode;
}) {
  const panel = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const element = panel.current;
    if (!element) return;
    const { width, height } = element.getBoundingClientRect();
    element.style.left = `${Math.max(8, Math.min(anchor.x, window.innerWidth - width - 8))}px`;
    element.style.top = `${Math.max(8, Math.min(anchor.y, window.innerHeight - height - 8))}px`;
    (element.querySelector<HTMLElement>('button:not(:disabled), input:not(:disabled)') ?? element).focus();
  }, [anchor]);

  useEffect(() => {
    function dismissOutside(event: PointerEvent) {
      if (event.target instanceof Node && !panel.current?.contains(event.target) && !anchor.trigger.contains(event.target)) {
        close(false);
      }
    }
    document.addEventListener('pointerdown', dismissOutside);
    return () => document.removeEventListener('pointerdown', dismissOutside);
  }, [anchor, close]);

  return (
    <div className="process-popup" role="dialog" aria-label={label} ref={panel} tabIndex={-1}
      onBlur={(event) => {
        if (event.relatedTarget instanceof Node && !event.currentTarget.contains(event.relatedTarget) &&
            !anchor.trigger.contains(event.relatedTarget)) close(false);
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.preventDefault();
          event.stopPropagation();
          close(true);
        }
      }}>
      {children}
    </div>
  );
}
