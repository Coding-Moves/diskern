import { useEffect, useMemo, useRef, useState } from 'react'
import { useLatestRelease } from '../hooks/useLatestRelease.js'
import {
  RELEASES_PAGE,
  matchDownloads,
  detectOS,
  formatBytes,
  formatDate,
} from '../lib/releases.js'
import { WindowsIcon, LinuxIcon, DownloadIcon, CheckIcon } from './icons.jsx'

const FIRST_RUN_GUIDE =
  'https://github.com/Coding-Moves/diskern/blob/main/docs/FIRST-RUN.md'

const OS_ICONS = {
  windows: WindowsIcon,
  linux: LinuxIcon,
}

export default function Downloads() {
  const { status, release, error } = useLatestRelease()
  const visitorOS = useMemo(() => detectOS(), [])

  return (
    <section id="download">
      <h2 className="section-title">Download</h2>
      <p className="section-subtitle">
        Pick your platform. All builds are unsigned for now — see the release
        notes for details.
      </p>

      <div className="downloads-card">
        {status === 'loading' && <LoadingState />}
        {status === 'error' && <FallbackState error={error} />}
        {status === 'success' && (
          <ReleaseState release={release} visitorOS={visitorOS} />
        )}
      </div>
    </section>
  )
}

function LoadingState() {
  return (
    <div className="downloads-skeleton">
      <div className="spinner" role="status" aria-label="Loading latest release" />
      <span>Fetching the latest release…</span>
      <div className="downloads-skeleton-grid" aria-hidden="true">
        <div className="downloads-skeleton-pill" />
        <div className="downloads-skeleton-pill" />
      </div>
    </div>
  )
}

function FallbackState({ error }) {
  return (
    <div className="downloads-fallback">
      <p>
        Couldn&apos;t load the latest release automatically — GitHub&apos;s API limits
        anonymous requests, or your connection blipped.
      </p>
      {error && <p className="downloads-fallback-detail">({error})</p>}
      <p>
        <a href={RELEASES_PAGE} target="_blank" rel="noopener noreferrer">
          <DownloadIcon style={{ width: 16, height: 16, display: 'inline', verticalAlign: '-3px' }} />
          {' '}View all releases on GitHub
        </a>
      </p>
    </div>
  )
}

function ReleaseState({ release, visitorOS }) {
  const downloads = matchDownloads(release.assets)
  const version = release.name || release.tag_name
  const notes = (release.body || '').trim()
  const truncatedNotes =
    notes.length > 420 ? `${notes.slice(0, 420).trimEnd()}…` : notes
  const [activeDownload, setActiveDownload] = useState(null)
  const timerRef = useRef(null)

  useEffect(() => {
    return () => {
      if (timerRef.current) clearTimeout(timerRef.current)
    }
  }, [])

  function handleDownloadClick(event, download) {
    if (
      event?.defaultPrevented ||
      (event?.button != null && event.button !== 0)
    ) {
      return
    }
    if (timerRef.current) clearTimeout(timerRef.current)
    setActiveDownload({
      id: download.id,
      label: download.label,
      phase: 'starting',
    })
    timerRef.current = setTimeout(() => {
      setActiveDownload({
        id: download.id,
        label: download.label,
        phase: 'started',
      })
    }, 850)
  }

  return (
    <>
      <div className="downloads-meta">
        <span className="downloads-version">{version}</span>
        <span className="downloads-date">
          Released {formatDate(release.published_at)}
        </span>
      </div>

      {downloads.length === 0 ? (
        <div className="downloads-fallback">
          <p>
            No installers are attached to this release yet.{' '}
            <a href={release.html_url} target="_blank" rel="noopener noreferrer">
              Check the release page
            </a>
            .
          </p>
        </div>
      ) : (
        <div className="downloads-grid">
          {downloads.map((d) => {
            const Icon = OS_ICONS[d.os] ?? DownloadIcon
            const recommended = d.os === visitorOS
            const isSelected = activeDownload?.id === d.id
            const isStarting = isSelected && activeDownload.phase === 'starting'
            const isStarted = isSelected && activeDownload.phase === 'started'
            const defaultSub = `${d.sublabel}${d.size ? ` · ${formatBytes(d.size)}` : ''}`
            const subText = isStarting
              ? 'Starting download…'
              : isStarted
                ? 'Download started · check your browser'
                : defaultSub

            return (
              <a
                key={d.id}
                href={d.url}
                onClick={(event) => handleDownloadClick(event, d)}
                className={`download-button${recommended ? ' is-recommended' : ''}${isStarting ? ' is-starting' : ''}${isStarted ? ' is-started' : ''}`}
              >
                <Icon className="os-icon" />
                <span className="download-label">
                  {d.label}
                  <span className="download-sub">{subText}</span>
                </span>
                <span className="download-trailing">
                  {recommended && <span className="recommended-badge">You</span>}
                  <span className="download-action-icon" aria-hidden="true">
                    {isStarted ? <CheckIcon /> : <DownloadIcon />}
                  </span>
                </span>
                <span className="download-progress-bar" aria-hidden="true" />
              </a>
            )
          })}
        </div>
      )}

      <p
        className="sr-only download-live-region"
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >
        {activeDownload
          ? activeDownload.phase === 'starting'
            ? `Starting download for ${activeDownload.label} (${version})…`
            : `Download started for ${activeDownload.label} (${version}).`
          : ''}
      </p>

      {activeDownload && (
        <div className="download-started-banner">
          <p>
            <strong>{activeDownload.label}</strong> ({version}) is on its way.
            Before your first scan, check the{' '}
            <a href={FIRST_RUN_GUIDE} target="_blank" rel="noopener noreferrer">
              safe first-run guide
            </a>{' '}
            or inspect checksums and assets on the{' '}
            <a href={release.html_url} target="_blank" rel="noopener noreferrer">
              GitHub release page
            </a>
            .
          </p>
        </div>
      )}

      {visitorOS === 'mac' && (
        <p className="downloads-notes-link" style={{ marginTop: 20 }}>
          A native macOS build isn&apos;t available yet — it&apos;s on the roadmap.
        </p>
      )}

      {notes && (
        <>
          <p className="downloads-notes">{truncatedNotes}</p>
          <a
            className="downloads-notes-link"
            href={release.html_url}
            target="_blank"
            rel="noopener noreferrer"
          >
            Read full release notes on GitHub →
          </a>
        </>
      )}
    </>
  )
}
