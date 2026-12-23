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
  void queryClient.invalidateQueries({ queryKey: ["queue"] });
  if (id) void queryClient.invalidateQueries({ queryKey: ["run", id] });
}

function invalidateQueue(queryClient: QueryClient) {
  void queryClient.invalidateQueries({ queryKey: ["queue"] });
  void queryClient.invalidateQueries({ queryKey: ["runs"] });
  void queryClient.invalidateQueries({ queryKey: ["sessions"] });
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

export function useProviderModels(enabled: boolean) {
  return useQuery({
    queryKey: ["provider", "models"],
    queryFn: api.listProviderModels,
    enabled,
    retry: 0,
    staleTime: 60_000,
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

export function useSkills() {
  return useQuery({
    queryKey: ["skills"],
    queryFn: api.listSkills,
    refetchInterval: 15_000,
    retry: 0,
  });
}

export function useTasks() {
  return useQuery({
    queryKey: ["tasks"],
    queryFn: api.listTasks,
  });
}

export function useCreateTask() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.createTask,
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["tasks"] });
    },
  });
}

export function useUpdateTask(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: Parameters<typeof api.updateTask>[1]) =>
      api.updateTask(id, input),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["tasks"] });
    },
  });
}

export function useDeleteTask() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.deleteTask,
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["tasks"] });
    },
  });
}

export function useSchedules() {
  return useQuery({
    queryKey: ["schedules"],
    queryFn: api.listSchedules,
    refetchInterval: 10_000,
  });
}

export function useCreateSchedule() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.createSchedule,
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["schedules"] });
    },
  });
}

export function useUpdateSchedule(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: Parameters<typeof api.updateSchedule>[1]) =>
      api.updateSchedule(id, input),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["schedules"] });
    },
  });
}

export function useUpdateScheduleById() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: { id: string; schedule: Parameters<typeof api.updateSchedule>[1] }) =>
      api.updateSchedule(input.id, input.schedule),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["schedules"] });
    },
  });
}

export function useDeleteSchedule() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.deleteSchedule,
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["schedules"] });
      void queryClient.invalidateQueries({ queryKey: ["sessions"] });
    },
  });
}

export function useRunSchedule() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.runSchedule,
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["schedules"] });
      void queryClient.invalidateQueries({ queryKey: ["queue"] });
      void queryClient.invalidateQueries({ queryKey: ["runs"] });
    },
  });
}

export function useTelegramSettings() {
  return useQuery({
    queryKey: ["telegram"],
    queryFn: api.getTelegram,
  });
}

export function useSaveTelegram() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.saveTelegram,
    onSuccess: (data) => {
      queryClient.setQueryData(["telegram"], data);
    },
  });
}

export function useTestTelegram() {
  return useMutation({
    mutationFn: api.testTelegram,
  });
}

export function useSaveSkillSecrets(name: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: {
      secrets?: Record<string, string>;
      clear?: string[];
      useKey?: boolean;
    }) => api.saveSkillSecrets(name, input),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["skills"] });
    },
  });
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

export function useQueue() {
  return useQuery({
    queryKey: ["queue"],
    queryFn: api.getQueue,
    refetchInterval: (query) => {
      const data = query.state.data;
      if (!data) return 1_000;
      return data.runningCount > 0 || data.queued.length > 0 ? 1_000 : 5_000;
    },
  });
}

export function useQueueSettings() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.updateQueueSettings,
    onSuccess: (data) => {
      queryClient.setQueryData(["queue"], data);
      invalidateQueue(queryClient);
    },
  });
}

export function usePauseQueue() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.pauseQueue,
    onSuccess: (data) => {
      queryClient.setQueryData(["queue"], data);
      invalidateQueue(queryClient);
    },
  });
}

export function useResumeQueue() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.resumeQueue,
    onSuccess: (data) => {
      queryClient.setQueryData(["queue"], data);
      invalidateQueue(queryClient);
    },
  });
}

export function useSessions() {
  return useQuery({
    queryKey: ["sessions"],
    queryFn: api.listSessions,
    refetchInterval: (query) => {
      const data = query.state.data;
      return data?.items.some((session) => session.hasActiveTurn)
        ? 1_000
        : 5_000;
    },
  });
}

export function useSession(id: string | undefined) {
  return useQuery({
    queryKey: ["session", id],
    queryFn: () => api.getSession(id!),
    enabled: Boolean(id),
    refetchInterval: (query) => {
      const data = query.state.data;
      if (!data) return 1_000;
      return data.hasActiveTurn ? 1_000 : 5_000;
    },
  });
}

export function useCreateSession() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.createSession,
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["sessions"] });
    },
  });
}

export function useCreateTurn(sessionId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: {
      prompt: string;
      model?: string;
      sessionId?: string;
    }) =>
      api.createTurn(input.sessionId ?? sessionId, {
        prompt: input.prompt,
        model: input.model,
      }),
    onSuccess: (run, input) => {
      const target = input.sessionId ?? run.sessionId ?? sessionId;
      void queryClient.invalidateQueries({ queryKey: ["session", target] });
      void queryClient.invalidateQueries({ queryKey: ["sessions"] });
      void queryClient.invalidateQueries({ queryKey: ["run", run.id] });
      void queryClient.invalidateQueries({ queryKey: ["queue"] });
    },
  });
}

export function useSessionFiles(id: string | undefined) {
  return useQuery({
    queryKey: ["session", id, "files"],
    queryFn: () => api.listSessionFiles(id!),
    enabled: Boolean(id),
  });
}

export function useUploadSessionFile(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (file: File) => api.uploadSessionFile(id, file),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["session", id, "files"] });
    },
  });
}

export function useDeleteSessionFile(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => api.deleteSessionFile(id, name),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["session", id, "files"] });
    },
  });
}

export function useDeleteSession(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => api.deleteSession(id),
    onSuccess: () => {
      queryClient.removeQueries({ queryKey: ["session", id] });
      void queryClient.invalidateQueries({ queryKey: ["sessions"] });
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
