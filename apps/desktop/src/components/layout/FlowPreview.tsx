import { useEffect } from "react";
import { useQueueJob } from "../../hooks/useQueueJob";
import { QueueLivePreview } from "./QueueLivePreview";

type FlowPreviewProps = {
  queued: boolean;
  held?: boolean;
};

export function FlowPreview({ queued, held = false }: FlowPreviewProps) {
  const { job, refresh } = useQueueJob(true);

  useEffect(() => {
    if (queued) {
      void refresh();
    }
  }, [queued, refresh]);

  return <QueueLivePreview job={job} queued={queued} held={held} />;
}
