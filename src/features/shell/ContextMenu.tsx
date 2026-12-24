// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Menu } from "@base-ui/react/menu";
import { useEffect, useState } from "react";
import { MenuItems } from "@/components/ui";
import { set, useStore } from "@/lib/store";

/** Every right-click menu, opened at a point. */
export function ContextMenu() {
  const menu = useStore((s) => s.menu);
  const [shown, setShown] = useState(menu);
  useEffect(() => {
    if (menu) setShown(menu);
  }, [menu]);
  const at = menu ?? shown;
  if (!at) return null;
  return (
    <Menu.Root key={`${at.x},${at.y}`} open={!!menu} onOpenChange={(o) => !o && set({ menu: null })}>
      <Menu.Portal>
        <Menu.Positioner
          anchor={{ getBoundingClientRect: () => new DOMRect(at.x, at.y, 0, 0) }}
          align="start"
          sideOffset={0}
          collisionPadding={6}
          className="z-[80]"
        >
          <Menu.Popup
            className="float menu"
            finalFocus={() => document.getElementById("cabinet") ?? undefined}
          >
            <MenuItems items={at.items} />
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}
