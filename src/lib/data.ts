// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import type { Filter } from "./ipc";
import { asError, ipc } from "./ipc";

export const useOverview = () => useQuery({ queryKey: ["overview"], queryFn: ipc.overview });
export const useFound = (filter: Filter, sort: string) =>
  useQuery({
    queryKey: ["find", filter, sort],
    queryFn: () => ipc.find(filter, sort),
    placeholderData: (old) => old,
  });
export const useFacets = (scope: string, on: boolean) =>
  useQuery({ queryKey: ["facets", scope], queryFn: () => ipc.facets(scope), enabled: on });
export const useLanguages = () => useQuery({ queryKey: ["languages"], queryFn: ipc.languages });
export const useFamily = (key: string | null | undefined) =>
  useQuery({ queryKey: ["family", key], queryFn: () => ipc.family(key ?? ""), enabled: !!key });
export const useRows = (ids: number[]) =>
  useQuery({
    queryKey: ["rows", ids],
    queryFn: () => ipc.rows(ids),
    enabled: ids.length > 0,
    placeholderData: (old) => old,
  });
export const useSheet = (id: number | null) =>
  useQuery({ queryKey: ["sheet", id], queryFn: () => ipc.sheet(id ?? 0), enabled: id !== null });
export const errorOf = (e: unknown) => asError(e);
