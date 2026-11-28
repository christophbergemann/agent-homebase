import {
  useMutation,
  useQuery,
  useQueryClient,
  type QueryClient,
} from "@tanstack/react-query";
import { api } from "./api";
import { isActiveStatus, type RunStatus } from "./types";

function invalidateRun(queryClient: QueryClient, id?: string) {
  void queryClient.invalidateQueries({ queryKey: ["runs"] });
  if (id) void queryClient.invalidateQueries({ queryKey: ["run", id] });
}

export function useHealth() {
  return useQuery({
    queryKey: ["health"],
    queryFn: api.health,
    refetchInterval: 15_000,
    retry: 0,
  });
}

export function useProvider() {
  return useQuery({
    queryKey: ["provider"],
    queryFn: api.getProvider,
    retry: 0,
  });
}

export function useSaveProvider() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.saveProvider,
    onSuccess: (data) => {
      queryClient.setQueryData(["provider"], data);
    },
  });
}

export function useTestProvider() {
  return useMutation({ mutationFn: api.testProvider });
}

export function useRuns(status?: RunStatus) {
  return useQuery({
    queryKey: ["runs", status ?? "all"],
    queryFn: () => api.listRuns(status),
    refetchInterval: (query) => {
      const data = query.state.data;
      return data?.items.some((run) => isActiveStatus(run.status))
        ? 1_000
        : 5_000;
    },
  });
}

export function useRun(id: string | undefined) {
  return useQuery({
    queryKey: ["run", id],
    queryFn: () => api.getRun(id!),
    enabled: Boolean(id),
    refetchInterval: (query) => {
      const data = query.state.data;
      if (!data) return 1_000;
      return isActiveStatus(data.status) ? 1_000 : false;
    },
  });
}

export function useCreateRun() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.createRun,
    onSuccess: (run) => {
      invalidateRun(queryClient, run.id);
    },
  });
}

export function useCancelRun(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => api.cancelRun(id),
    onSuccess: (run) => {
      queryClient.setQueryData(["run", id], run);
      invalidateRun(queryClient, id);
    },
  });
}

export function useDeleteRun(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => api.deleteRun(id),
    onSuccess: () => {
      queryClient.removeQueries({ queryKey: ["run", id] });
      invalidateRun(queryClient);
    },
  });
}

export function useRunLogs(id: string, active: boolean) {
  return useQuery({
    queryKey: ["run", id, "logs"],
    queryFn: () => api.getLogs(id),
    enabled: Boolean(id),
    refetchInterval: active ? 2_000 : false,
    retry: 0,
  });
}

export function useArtifactText(
  runId: string,
  path: string | undefined,
  enabled: boolean,
) {
  return useQuery({
    queryKey: ["run", runId, "artifact", path],
    queryFn: () => api.getArtifactText(runId, path!),
    enabled: enabled && Boolean(path),
    retry: 0,
  });
}
