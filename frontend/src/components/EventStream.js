import React, { useState, useEffect, useRef } from 'react';
import './EventStream.css';

function EventStream({ onEvent }) {
  const [events, setEvents] = useState([]);
  const [connected, setConnected] = useState(false);
  const [expanded, setExpanded] = useState(true);
  const wsRef = useRef(null);

  useEffect(() => {
    connectToEventStream();

    return () => {
      if (wsRef.current) {
        wsRef.current.close();
      }
    };
  }, []);

  const connectToEventStream = () => {
    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const wsUrl = `${protocol}//${window.location.hostname}:3000/ws/events`;

    try {
      const ws = new WebSocket(wsUrl);

      ws.onopen = () => {
        console.log('✅ Connected to event stream');
        setConnected(true);
      };

      ws.onmessage = (event) => {
        try {
          const data = JSON.parse(event.data);
          handleEvent(data);
        } catch (error) {
          console.error('Error parsing event:', error);
        }
      };

      ws.onerror = (error) => {
        console.error('Event stream error:', error);
      };

      ws.onclose = () => {
        console.log('❌ Event stream disconnected, reconnecting in 3s...');
        setConnected(false);
        setTimeout(connectToEventStream, 3000);
      };

      wsRef.current = ws;
    } catch (error) {
      console.error('Error creating event stream:', error);
    }
  };

  const handleEvent = (event) => {
    // Add to events list
    setEvents((prev) => [event, ...prev].slice(0, 50)); // Keep last 50 events

    // Notify parent component
    if (onEvent) {
      onEvent(event);
    }
  };

  const getEventIcon = (type) => {
    switch (type) {
      case 'TransferStarted':
        return '🚀';
      case 'ChunkTransferred':
        return '📦';
      case 'TransferProgress':
        return '📊';
      case 'TransferCompleted':
        return '✅';
      case 'TransferFailed':
        return '❌';
      case 'TransferPaused':
        return '⏸️';
      case 'TransferResumed':
        return '▶️';
      default:
        return '📨';
    }
  };

  const getEventClass = (type) => {
    switch (type) {
      case 'TransferStarted':
        return 'event-started';
      case 'TransferProgress':
        return 'event-progress';
      case 'TransferCompleted':
        return 'event-completed';
      case 'TransferFailed':
        return 'event-failed';
      default:
        return 'event-default';
    }
  };

  const formatTime = () => {
    return new Date().toLocaleTimeString();
  };

  const formatBytes = (bytes) => {
    if (!bytes) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return Math.round(bytes / Math.pow(k, i) * 100) / 100 + ' ' + sizes[i];
  };

  const renderEventDetails = (event) => {
    const { type, data } = event;

    switch (type) {
      case 'TransferStarted':
        return (
          <>
            <div className="event-title">Transfer Started</div>
            <div className="event-details">
              <span className="detail-label">File:</span> {data.file_name}
            </div>
            <div className="event-details">
              <span className="detail-label">Size:</span> {formatBytes(data.file_size)}
            </div>
            <div className="event-details">
              <span className="detail-label">Priority:</span> {data.priority}
            </div>
          </>
        );

      case 'ChunkTransferred':
        return (
          <>
            <div className="event-title">Chunk {data.chunk_number}/{data.total_chunks}</div>
            <div className="event-details">
              {formatBytes(data.bytes_transferred)} transferred
            </div>
          </>
        );

      case 'TransferProgress':
        return (
          <>
            <div className="event-title">Progress Update</div>
            <div className="event-details">
              <span className="detail-label">Progress:</span> {data.progress_percent.toFixed(1)}%
            </div>
            <div className="event-details">
              <span className="detail-label">Speed:</span> {data.speed_mbps.toFixed(1)} Mbps
            </div>
          </>
        );

      case 'TransferCompleted':
        return (
          <>
            <div className="event-title">Transfer Completed</div>
            <div className="event-details">
              <span className="detail-label">Duration:</span> {data.duration_sec.toFixed(1)}s
            </div>
            <div className="event-details">
              <span className="detail-label">Avg Speed:</span> {data.average_speed_mbps.toFixed(1)} Mbps
            </div>
          </>
        );

      case 'TransferFailed':
        return (
          <>
            <div className="event-title">Transfer Failed</div>
            <div className="event-details error">{data.error}</div>
          </>
        );

      case 'TransferPaused':
        return <div className="event-title">Transfer Paused</div>;

      case 'TransferResumed':
        return <div className="event-title">Transfer Resumed</div>;

      default:
        return <div className="event-title">{type}</div>;
    }
  };

  const clearEvents = () => {
    setEvents([]);
  };

  return (
    <div className="event-stream">
      <div className="event-stream-header">
        <div className="event-stream-title">
          <span className="event-stream-icon">📡</span>
          <span>Real-time Events</span>
          <span className={`connection-status ${connected ? 'connected' : 'disconnected'}`}>
            {connected ? '🟢 Live' : '🔴 Offline'}
          </span>
        </div>
        <div className="event-stream-actions">
          <button className="btn-small" onClick={clearEvents}>Clear</button>
          <button className="btn-small" onClick={() => setExpanded(!expanded)}>
            {expanded ? '−' : '+'}
          </button>
        </div>
      </div>

      {expanded && (
        <div className="event-stream-content">
          {events.length === 0 ? (
            <div className="event-stream-empty">
              <p>Waiting for events...</p>
              <p className="event-stream-hint">
                {connected ? 'Upload a file to see real-time events' : 'Connecting to event stream...'}
              </p>
            </div>
          ) : (
            <div className="events-list">
              {events.map((event, index) => (
                <div key={index} className={`event-item ${getEventClass(event.type)}`}>
                  <div className="event-icon">{getEventIcon(event.type)}</div>
                  <div className="event-content">
                    {renderEventDetails(event)}
                    <div className="event-time">{formatTime()}</div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

export default EventStream;
