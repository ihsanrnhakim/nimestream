import { useState, useEffect } from 'react';
import { Link, useParams } from 'react-router-dom';
import SynopsisBox from '../components/SynopsisBox';

export function BatchDetailPage() {
  const { slug } = useParams();
  const [batch, setBatch] = useState(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    setLoading(true);
    fetch(`/api/batch/${slug}`)
      .then((r) => (r.ok ? r.json() : null))
      .then((data) => {
        setBatch(data);
        setLoading(false);
      })
      .catch(() => setLoading(false));
  }, [slug]);

  return (
    <main>
      <div className="section-wrapper">
        {loading ? (
          <p style={{ color: 'var(--text-muted)' }}>Memuat link batch...</p>
        ) : !batch ? (
          <p style={{ color: 'var(--text-muted)' }}>Batch tidak ditemukan.</p>
        ) : (
          <div className="download-box">
            <h1 className="section-title">{batch.title}</h1>
            {(batch.downloads || []).map((dl, idx) => (
              <div key={idx} className="download-row">
                <span className="download-quality">{dl.quality}</span>
                <div className="download-links">
                  {(dl.links || []).map((link, j) => (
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
    </main>
  );
}

export function KusoBatchDetailPage() {
  const { slug } = useParams();
  const [data, setData] = useState(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    setLoading(true);
    fetch(`/api/kusonime/detail/${slug}`)
      .then((r) => (r.ok ? r.json() : null))
      .then((json) => {
        setData(json);
        setLoading(false);
      })
      .catch(() => setLoading(false));
  }, [slug]);

  if (loading) {
    return (
      <main>
        <div className="section-wrapper" style={{ padding: '3rem 1rem', textAlign: 'center' }}>
          <p style={{ color: 'var(--text-muted)', fontWeight: 700 }}>Memuat batch Kusonime...</p>
        </div>
      </main>
    );
  }

  if (!data) {
    return (
      <main>
        <div className="section-wrapper" style={{ padding: '3rem 1rem', textAlign: 'center' }}>
          <h1>Batch tidak ditemukan</h1>
          <Link to="/batch-list" className="btn-download" style={{ marginTop: '1rem', display: 'inline-block' }}>
            Kembali ke Daftar Batch
          </Link>
        </div>
      </main>
    );
  }

  return (
    <main style={{ position: 'relative' }}>
      {data.thumb && (
        <div
          className="detail-backdrop-bg"
          style={{
            backgroundImage: `url(/api/img?url=${encodeURIComponent(data.thumb)})`,
          }}
        />
      )}

      <div className="detail-container" style={{ position: 'relative', zIndex: 1 }}>
        <div className="detail-sidebar">
          <img
            src={data.thumb ? `/api/img?url=${encodeURIComponent(data.thumb)}` : '/placeholder.svg'}
            alt={data.title}
            className="detail-thumb"
          />

          <div className="info-box">
            {Object.entries(data.info || {}).map(([k, v]) => (
              <div key={k} className="info-item">
                <span className="info-label">{k}</span>
                <span className="info-value">{v}</span>
              </div>
            ))}
          </div>
        </div>

        <div className="detail-main">
          <h1 className="detail-title" style={{ marginBottom: '1rem' }}>
            {data.title}
          </h1>

          {data.sinopsis && (
            <div style={{ marginBottom: '1.5rem' }}>
              <h2 className="section-title">Sinopsis</h2>
              <SynopsisBox htmlContent={data.sinopsis} />
            </div>
          )}

          <div className="download-box">
            <h2 className="section-title">Download Batch</h2>
            {(data.downloads || []).map((group, idx) => (
              <div key={idx} style={{ marginBottom: '1.25rem' }}>
                <h3 style={{ fontSize: '0.95rem', color: 'var(--color-turquoise)', marginBottom: '0.5rem' }}>
                  {group.title}
                </h3>
                {(group.links || []).map((row, rIdx) => (
                  <div key={rIdx} className="download-row">
                    <span className="download-quality">{row.quality}</span>
                    <div className="download-links">
                      {(row.servers || []).map((srv, sIdx) => (
                        <a
                          key={sIdx}
                          href={srv.url}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="btn-download"
                        >
                          {srv.server}
                        </a>
                      ))}
                    </div>
                  </div>
                ))}
              </div>
            ))}
          </div>
        </div>
      </div>
    </main>
  );
}
