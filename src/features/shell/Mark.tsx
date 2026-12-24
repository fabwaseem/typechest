// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
/** A piece of type, face up, in its brass-edged compartment. */
export function Mark({ size }: { size: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true">
      <path fill="var(--brass)" d="M1 1h30v30H1z" />
      <path fill="var(--blue)" d="M4 4h24v24H4z" />
      <path
        fill="var(--on-blue)"
        d="M9 9h14v5h-2.2c-.3-1.7-1-2.4-2.6-2.4h-.7v9.2c0 1 .4 1.4 2 1.5V24h-7v-1.7c1.600-.1 2-.5 2-1.500v-9.200h-.700c-1.600 0-2.300.700-2.600 2.400H9z"
      />
    </svg>
  );
}
