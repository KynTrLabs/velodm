import React, { useEffect, useMemo, useRef, useState } from "react";
import { api } from "./lib/api";
import type {
  AppSettings,
  DownloadHeaders,
  DownloadTask,
  SidebarFilter,
} from "./types/download";
import { Sidebar } from "./components/Sidebar";
import { TopBar } from "./components/TopBar";
import { DownloadList } from "./components/DownloadList";
import { DownloadDetailPanel } from "./components/DownloadDetailPanel";
import { AddDownloadModal } from "./components/AddDownloadModal";
import { MediaDownloaderView } from "./components/MediaDownloaderView";
import { QueueSchedulerView } from "./components/QueueSchedulerView";
import { SettingsModal } from "./components/SettingsModal";
import { RefreshUrlModal } from "./components/RefreshUrlModal";
import { DeleteConfirmModal } from "./components/DeleteConfirmModal";

interface PendingDialogState {
  url: string;
  filename?: string | null;
  headers?: DownloadHeaders | null;
}

export const App: React.FC = () => {
  const [tasks, setTasks] = useState<DownloadTask[]>([]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [activeFilter, setActiveFilter] = useState<SidebarFilter>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [addDialog, setAddDialog] = useState<PendingDialogState | null>(null);
  const [refreshTarget, setRefreshTarget] = useState<DownloadTask | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<DownloadTask | null>(null);
  const [incomingMedia, setIncomingMedia] = useState<{
    url: string;
    headers?: DownloadHeaders | null;
  } | null>(null);

  // Speed history per download_id (up to 60 samples)
  const speedHistoryRef = useRef<Record<string, number[]>>({});
  const [, setHistoryTick] = useState(0);

  useEffect(() => {
    let mounted = true;

    const loadInitial = async () => {
      try {
        const [list, cfg, pending] = await Promise.all([
          api.listDownloads(),
          api.getSettings(),
          api.frontendReady(),
        ]);
        if (!mounted) return;
        setTasks(list);
        setSettings(cfg);
        if (pending.media.length > 0) {
          const req = pending.media[pending.media.length - 1];
          setIncomingMedia({
            url: req.url,
            headers: {
              cookie: req.cookie,
              referer: req.referer,
              user_agent: req.user_agent,
              custom: req.custom_headers,
            },
          });
          setActiveFilter("media");
        } else if (pending.downloads.length > 0) {
          const req = pending.downloads[pending.downloads.length - 1];
          setAddDialog({
            url: req.url,
            filename: req.filename,
            headers: {
              cookie: req.cookie,
              referer: req.referer,
              user_agent: req.user_agent,
              custom: req.custom_headers,
            },
          });
        }
      } catch (err) {
        console.error("Initial load error:", err);
      }
    };

    loadInitial();

    const unlistenPromises = [
      api.onProgress((evt) => {
        // Record speed history sample
        const arr = speedHistoryRef.current[evt.download_id] ?? [];
        const next = [...arr.slice(-59), evt.speed_bps];
        speedHistoryRef.current[evt.download_id] = next;
        setHistoryTick((t) => t + 1);

        setTasks((prev) =>
          prev.map((t) =>
            t.id === evt.download_id
              ? {
                  ...t,
                  status: evt.status,
                  total_bytes: evt.total_bytes || t.total_bytes,
                  downloaded_bytes: evt.downloaded_bytes,
                  speed_bps: evt.speed_bps,
                  eta_seconds: evt.eta_seconds,
                  segments: evt.segments.length > 0 ? evt.segments : t.segments,
                  error_message: evt.error_message,
                }
              : t
          )
        );
      }),
      api.onDownloadAdded((task) => {
        setTasks((prev) => {
          if (prev.some((t) => t.id === task.id)) return prev;
          return [task, ...prev];
        });
      }),
      api.onClipboardUrl((url) => {
        setAddDialog((cur) => cur ?? { url });
      }),
      api.onIncomingDownload((req) => {
        setAddDialog({
          url: req.url,
          filename: req.filename,
          headers: {
            cookie: req.cookie,
            referer: req.referer,
            user_agent: req.user_agent,
            custom: req.custom_headers,
          },
        });
      }),
      api.onIncomingMedia((req) => {
        setIncomingMedia({
          url: req.url,
          headers: {
            cookie: req.cookie,
            referer: req.referer,
            user_agent: req.user_agent,
            custom: req.custom_headers,
          },
        });
        setActiveFilter("media");
      }),
      api.onSettingsUpdated((s) => {
        setSettings(s);
      }),
    ];

    return () => {
      mounted = false;
      Promise.all(unlistenPromises).then((fns) => fns.forEach((fn) => fn()));
    };
  }, []);

  const filteredTasks = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return tasks.filter((t) => {
      if (activeFilter === "active") {
        if (
          t.status !== "downloading" &&
          t.status !== "merging" &&
          t.status !== "queued" &&
          t.status !== "paused"
        ) {
          return false;
        }
      } else if (activeFilter === "completed") {
        if (t.status !== "completed") return false;
      } else if (
        activeFilter !== "all" &&
        activeFilter !== "media" &&
        activeFilter !== "scheduler"
      ) {
        if (t.category !== activeFilter) return false;
      }
      if (q) {
        return (
          t.filename.toLowerCase().includes(q) || t.url.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [tasks, activeFilter, searchQuery]);

  const selectedTask = useMemo(
    () => tasks.find((t) => t.id === selectedId) ?? null,
    [tasks, selectedId]
  );

  const globalSpeedBps = useMemo(
    () =>
      tasks
        .filter((t) => t.status === "downloading")
        .reduce((sum, t) => sum + (t.speed_bps || 0), 0),
    [tasks]
  );

  const handlePause = async (id: string) => {
    await api.pauseDownload(id);
  };

  const handleResume = async (id: string) => {
    await api.resumeDownload(id);
  };

  const handleDelete = async (id: string, deleteFile: boolean) => {
    await api.deleteDownload(id, deleteFile);
    setTasks((prev) => prev.filter((t) => t.id !== id));
    if (selectedId === id) setSelectedId(null);
  };

  const handleGlobalSpeedLimit = async (bps: number) => {
    if (!settings) return;
    const updated = await api.updateSettings({
      ...settings,
      global_speed_limit_bps: bps,
    });
    setSettings(updated);
  };

  const handleTaskSpeedLimit = async (id: string, bps: number) => {
    await api.setTaskSpeedLimit(id, bps);
    setTasks((prev) =>
      prev.map((t) => (t.id === id ? { ...t, speed_limit_bps: bps } : t))
    );
  };

  return (
    <div className="h-screen w-screen flex bg-[#0B0D12] text-[#F3F4F6] overflow-hidden">
      <Sidebar
        activeFilter={activeFilter}
        onSelectFilter={setActiveFilter}
        tasks={tasks}
        globalSpeedBps={globalSpeedBps}
        speedLimitBps={settings?.global_speed_limit_bps ?? 0}
        onOpenSettings={() => setShowSettings(true)}
      />

      <main className="flex-1 flex flex-col min-w-0 bg-[#0B0D12]">
        <TopBar
          searchQuery={searchQuery}
          onSearchChange={setSearchQuery}
          onAddClick={() => setAddDialog({ url: "" })}
          onPauseAll={() => api.pauseAll()}
          onResumeAll={() => api.resumeAll()}
          speedLimitBps={settings?.global_speed_limit_bps ?? 0}
          onChangeSpeedLimit={handleGlobalSpeedLimit}
        />

        {activeFilter === "media" ? (
          <MediaDownloaderView
            initialUrl={incomingMedia?.url}
            initialHeaders={incomingMedia?.headers}
            defaultDownloadDir={settings?.default_download_dir}
            defaultMediaQuality={settings?.default_media_quality}
            onStarted={(taskId) => {
              setSelectedId(taskId);
              setActiveFilter("all");
            }}
          />
        ) : activeFilter === "scheduler" ? (
          <QueueSchedulerView />
        ) : (
          <div className="flex-1 flex flex-col min-h-0">
            <DownloadList
              tasks={filteredTasks}
              selectedId={selectedId}
              onSelect={(id) =>
                setSelectedId((cur) => (cur === id ? null : id))
              }
              onPause={handlePause}
              onResume={handleResume}
              onRequestDelete={(t) => setDeleteTarget(t)}
              onRequestRefreshUrl={(t) => setRefreshTarget(t)}
              onOpenFile={(p) => api.openFile(p)}
              onOpenFolder={(p) => api.openInFolder(p)}
            />

            {selectedTask && (
              <DownloadDetailPanel
                task={selectedTask}
                speedHistory={speedHistoryRef.current[selectedTask.id] ?? []}
                onClose={() => setSelectedId(null)}
                onSetTaskSpeedLimit={handleTaskSpeedLimit}
                onRequestRefreshUrl={(t) => setRefreshTarget(t)}
                onOpenFolder={(p) => api.openInFolder(p)}
              />
            )}
          </div>
        )}
      </main>

      {addDialog && settings && (
        <AddDownloadModal
          initialUrl={addDialog.url}
          initialFilename={addDialog.filename}
          initialHeaders={addDialog.headers}
          settings={settings}
          onClose={() => setAddDialog(null)}
          onAdded={(taskId) => {
            setSelectedId(taskId);
            setActiveFilter("all");
          }}
        />
      )}

      {showSettings && settings && (
        <SettingsModal
          settings={settings}
          onClose={() => setShowSettings(false)}
          onSaved={setSettings}
        />
      )}

      {refreshTarget && (
        <RefreshUrlModal
          task={refreshTarget}
          onClose={() => setRefreshTarget(null)}
          onRefreshed={(updated) => {
            setTasks((prev) =>
              prev.map((t) => (t.id === updated.id ? updated : t))
            );
          }}
        />
      )}

      {deleteTarget && (
        <DeleteConfirmModal
          task={deleteTarget}
          onClose={() => setDeleteTarget(null)}
          onConfirm={async (deleteFile) => {
            const targetId = deleteTarget.id;
            setDeleteTarget(null);
            await handleDelete(targetId, deleteFile);
          }}
        />
      )}
    </div>
  );
};

export default App;
