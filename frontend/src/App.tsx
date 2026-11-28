import { Route, Routes } from "react-router-dom";
import { Layout } from "./components/Layout";
import { RunsPage } from "./pages/RunsPage";
import { RunDetailPage } from "./pages/RunDetailPage";
import { SettingsPage } from "./pages/SettingsPage";

function NotFoundPage() {
  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900/50 p-8 text-center">
      <h1 className="text-lg font-semibold text-slate-200">Page not found</h1>
      <p className="mt-2 text-sm text-slate-400">
        The page you requested does not exist.
      </p>
    </div>
  );
}

export default function App() {
  return (
    <Routes>
      <Route element={<Layout />}>
        <Route index element={<RunsPage />} />
        <Route path="runs/:id" element={<RunDetailPage />} />
        <Route path="settings" element={<SettingsPage />} />
        <Route path="*" element={<NotFoundPage />} />
      </Route>
    </Routes>
  );
}
