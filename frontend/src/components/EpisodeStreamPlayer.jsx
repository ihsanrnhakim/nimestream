import { useState, useEffect, useRef } from 'react';
import { Link } from 'react-router-dom';
import { showSakugaToast } from '../utils/sakuga';

export default function EpisodeStreamPlayer({ episode, slug }) {
  const [resolvedEpisode, setResolvedEpisode] = useState(episode);
  const [currentIframeSrc, setCurrentIframeSrc] = useState(episode.defaultStreamUrl || '');
  const [activeMirror, setActiveMirror] = useState(null);
  const [copied, setCopied] = useState(false);
  const [resolving, setResolving] = useState(false);
  const [iframeLoading, setIframeLoading] = useState(false);
  const [loadingMirrors, setLoadingMirrors] = useState(false);
  const [isBlockedIframe, setIsBlockedIframe] = useState(false);
  const copyBtnRef = useRef(null);

  const handleCopyLink = () => {
    navigator.clipboard.writeText(window.location.href).then(() => {
      setCopied(true);
      if (copyBtnRef.current && typeof copyBtnRef.current.done === 'function') {
        copyBtnRef.current.done();
      }
      showSakugaToast('Link episode disalin!');
      setTimeout(() => setCopied(false), 2000);
    });
  };

  const sanitizePlayerUrl = (url) => {
    if (!url) return '';
    if (url.includes('pixeldrain.com/u/')) {
      return url.replace('pixeldrain.com/u/', 'pixeldrain.com/api/file/') + '?embed';
    }
    return url;
  };

  const checkIsBlockedIframe = (url) => {
    if (!url) return false;
    const lowerUrl = url.toLowerCase();
    const blockedDomains = [
      'desustream',
      'odstream',
      'mega.nz',
      'mediafire.com',
      'drive.google.com/file',
      'google.com/open',
    ];
    if (lowerUrl.includes('pixeldrain.com') && !lowerUrl.includes('api/file')) {
      return true;
    }
    return blockedDomains.some((domain) => lowerUrl.includes(domain));
  };

  useEffect(() => {
    setResolvedEpisode(episode);
    const sanitizedDefault = sanitizePlayerUrl(episode.defaultStreamUrl || '');
    setCurrentIframeSrc(sanitizedDefault);
    setIsBlockedIframe(checkIsBlockedIframe(sanitizedDefault));
    setActiveMirror(null);
    setLoadingMirrors(true);
    setIframeLoading(false);

    const queryParams = window.location.search;
    fetch(`/api/episode/${slug}/mirrors${queryParams}`)
      .then((res) => (res.ok ? res.json() : null))
      .then((mirrorsData) => {
        if (!mirrorsData) return;
        setResolvedEpisode((prev) => {
          const mergedMirrors = [...(prev.mirrors || [])];
          (mirrorsData.mirrors || []).forEach((nm) => {
            const exists = mergedMirrors.some(
              (om) => om.content === nm.content && om.server === nm.server
            );
            if (!exists) mergedMirrors.push(nm);
          });

          const mergedDownloads = [...(prev.downloads || [])];
          (mirrorsData.downloads || []).forEach((nd) => {
            const targetRow = mergedDownloads.find(
              (od) => od.quality.toLowerCase() === nd.quality.toLowerCase()
            );
            if (targetRow) {
              nd.links.forEach((nl) => {
                if (!targetRow.links.some((ol) => ol.href === nl.href)) {
                  targetRow.links.push({
                    ...nl,
                    server: `${nl.server} (${nd.source || 'Mirror'})`,
                  });
                }
              });
            } else {
              mergedDownloads.push({
                quality: nd.quality,
                source: nd.source,
                links: nd.links.map((nl) => ({
                  ...nl,
                  server: `${nl.server} (${nd.source || 'Mirror'})`,
                })),
              });
            }
          });

          return {
            ...prev,
            mirrors: mergedMirrors,
            downloads: mergedDownloads,
          };
        });
      })
      .catch((err) => console.error('Failed to load background mirrors:', err))
      .finally(() => setLoadingMirrors(false));
  }, [episode, slug]);

  const resolveMirror = async (mirror, index) => {
    if (activeMirror === index) return;

    setIframeLoading(true);
    const isDirectUrl = /^(https?:)?\/\//i.test(mirror.content);
    if (isDirectUrl || (mirror.source && mirror.source !== 'Otakudesu')) {
      const sanitizedUrl = sanitizePlayerUrl(mirror.content);
      const isBlocked = checkIsBlockedIframe(sanitizedUrl);
      setCurrentIframeSrc(sanitizedUrl);
      setIsBlockedIframe(isBlocked);
      setActiveMirror(index);
      setIframeLoading(false);
      showSakugaToast(`Server: ${mirror.server}`);
      if (isBlocked) window.open(sanitizedUrl, '_blank');
      return;
    }

    setResolving(true);
    setActiveMirror(index);
    try {
      const res = await fetch('/api/stream', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content: mirror.content }),
      });
      const data = await res.json();
      if (data.src) {
        const sanitizedUrl = sanitizePlayerUrl(data.src);
        const isBlocked = checkIsBlockedIframe(sanitizedUrl);
        setCurrentIframeSrc(sanitizedUrl);
        setIsBlockedIframe(isBlocked);
        showSakugaToast(`Server: ${mirror.server}`);
        if (isBlocked) window.open(sanitizedUrl, '_blank');
      } else {
        showSakugaToast('Gagal memuat mirror. Pilih server lain.');
        setIframeLoading(false);
      }
    } catch (e) {
      console.error(e);
      showSakugaToast('Error memuat video player.');
      setIframeLoading(false);
    } finally {
      setResolving(false);
    }
  };

  const groupedMirrors = (resolvedEpisode.mirrors || []).reduce((acc, curr) => {
    const serverLabel =
      curr.source && curr.source !== 'Otakudesu' ? `${curr.server} (${curr.source})` : curr.server;
    if (!acc[curr.quality]) acc[curr.quality] = [];
    acc[curr.quality].push({ ...curr, server: serverLabel });
    return acc;
  }, {});

  return (
    <div className="stream-container">
      <div className="player-column">
        <div className="player-wrapper">
          <div className="aspect-ratio-video">
            {resolving && (
              <div
                style={{
                  position: 'absolute',
                  inset: 0,
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  backgroundColor: '#050608',
                  color: 'var(--color-accent)',
                  fontWeight: 'bold',
                  zIndex: 10,
                }}
              >
                Menyiapkan player, harap tunggu...
              </div>
            )}

            {iframeLoading && !resolving && (
              <div
                style={{
                  position: 'absolute',
                  inset: 0,
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  backgroundColor: 'rgba(5, 6, 8, 0.85)',
                  color: '#fff',
                  fontSize: '0.9rem',
                  zIndex: 9,
                }}
              >
                Memuat video...
              </div>
            )}

            {isBlockedIframe ? (
              <div
                style={{
                  position: 'absolute',
                  inset: 0,
                  display: 'flex',
                  flexDirection: 'column',
                  alignItems: 'center',
                  justifyContent: 'center',
                  backgroundColor: '#050608',
                  color: '#fff',
                  padding: '1.5rem',
                  textAlign: 'center',
                  zIndex: 8,
                }}
              >
                <p style={{ marginBottom: '1rem', color: 'var(--color-accent)', fontWeight: 'bold' }}>
                  Server ini memblokir pemutaran langsung di dalam website (iframe embed).
                </p>
                <a
                  href={currentIframeSrc}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="btn-download"
                  style={{ padding: '0.6rem 1.2rem', fontSize: '0.9rem', borderRadius: '8px' }}
                >
                  🚀 Tonton di Tab Baru (External Player)
                </a>
              </div>
            ) : (
              <iframe
                src={currentIframeSrc}
                allowFullScreen={true}
                referrerPolicy="no-referrer"
                sandbox="allow-scripts allow-same-origin allow-forms allow-pointer-lock allow-popups allow-popups-to-escape-sandbox allow-presentation"
                onLoad={() => setIframeLoading(false)}
              />
            )}
          </div>
        </div>

        <div className="stream-meta">
          <div
            style={{
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              flexWrap: 'wrap',
              gap: '0.8rem',
              marginBottom: '1rem',
            }}
          >
            <h1
              className="stream-title"
              style={{
                margin: 0,
                minWidth: 0,
                overflow: 'hidden',
                textOverflow: 'ellipsis',
                whiteSpace: 'nowrap',
              }}
            >
              {resolvedEpisode.title}
            </h1>
            <div style={{ display: 'flex', gap: '0.5rem', flexShrink: 0, alignItems: 'center' }}>
              <sakuga-button
                ref={copyBtnRef}
                variant="secondary"
                onClick={handleCopyLink}
                style={{ fontSize: '0.75rem' }}
              >
                {copied ? '✓ Tersalin' : '🔗 Salin Link'}
              </sakuga-button>
              <a
                href={`https://wa.me/?text=${encodeURIComponent(
                  resolvedEpisode.title + ' - ' + window.location.href
                )}`}
                target="_blank"
                rel="noopener noreferrer"
                className="btn-download"
                style={{
                  fontSize: '0.75rem',
                  padding: '0.35rem 0.65rem',
                  borderRadius: '6px',
                  background: 'rgba(37,211,102,0.1)',
                  color: '#25d366',
                }}
              >
                WhatsApp
              </a>
              {currentIframeSrc && (
                <a
                  href={currentIframeSrc}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="btn-download"
                  style={{ fontSize: '0.75rem', padding: '0.35rem 0.65rem', borderRadius: '6px' }}
                >
                  🗗 Tab Baru
                </a>
              )}
            </div>
          </div>

          <div className="nav-buttons">
            {resolvedEpisode.prevSlug ? (
              <Link to={`/episode/${resolvedEpisode.prevSlug}`} className="btn-nav">
                &larr; Prev Episode
              </Link>
            ) : (
              <span className="btn-nav disabled">&larr; Prev Episode</span>
            )}

            {resolvedEpisode.animeSlug && (
              <Link to={`/anime/${resolvedEpisode.animeSlug}`} className="btn-all">
                Semua Episode
              </Link>
            )}

            {resolvedEpisode.nextSlug ? (
              <Link to={`/episode/${resolvedEpisode.nextSlug}`} className="btn-nav">
                Next Episode &rarr;
              </Link>
            ) : (
              <span className="btn-nav disabled">Next Episode &rarr;</span>
            )}
          </div>
        </div>
      </div>

      <div className="mirror-panel">
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            marginBottom: '0.8rem',
          }}
        >
          <h3 className="section-title" style={{ margin: 0 }}>
            Pilih Server
          </h3>
          {loadingMirrors && (
            <span style={{ fontSize: '0.72rem', color: 'var(--color-accent)' }}>
              Mencari mirror...
            </span>
          )}
        </div>
        {Object.keys(groupedMirrors).length === 0 ? (
          <p style={{ color: 'var(--text-muted)', fontSize: '0.85rem' }}>
            Server alternatif tidak tersedia.
          </p>
        ) : (
          Object.entries(groupedMirrors).map(([quality, list]) => (
            <div key={quality} className="mirror-group">
              <div className="mirror-label">Kualitas {quality}</div>
              <div className="mirror-grid">
                {list.map((mirror, idx) => {
                  const itemIndex = `${quality}-${idx}`;
                  return (
                    <button
                      key={idx}
                      className={`btn-mirror ${activeMirror === itemIndex ? 'active' : ''}`}
                      onClick={() => resolveMirror(mirror, itemIndex)}
                    >
                      {mirror.server}
                    </button>
                  );
                })}
              </div>
            </div>
          ))
        )}
      </div>

      {(resolvedEpisode.downloads || []).length > 0 && (
        <div className="download-box">
          <h3 className="section-title">Download Episode</h3>
          {resolvedEpisode.downloads.map((dl, idx) => (
            <div key={idx} className="download-row">
              <span className="download-quality">{dl.quality}</span>
              <div className="download-links">
                {dl.links.map((link, j) => (
                  <a
                    key={j}
                    href={link.href}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="btn-download"
                  >
                    {link.server}
                  </a>
                ))}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
