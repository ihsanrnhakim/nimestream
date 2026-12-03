import { useState, useEffect } from 'react';
import { Link, useParams } from 'react-router-dom';
import BookmarkButton from '../components/BookmarkButton';
import SynopsisBox from '../components/SynopsisBox';
import KusonimeBatchLink from '../components/KusonimeBatchLink';

export default function AnimeDetailPage() {
  const { slug } = useParams();
  const [anime, setAnime] = useState(null);
  const [loading, setLoading] = useState(true);
  const [notFound, setNotFound] = useState(false);

  useEffect(() => {
    setLoading(true);
    setNotFound(false);
    fetch(`/api/anime/${slug}`)
      .then((r) => {
        if (r.status === 404) {
          setNotFound(true);
          return null;
        }
        return r.ok ? r.json() : null;
      })
      .then((data) => {
        if (!data) setNotFound(true);
        setAnime(data);
        setLoading(false);
      })
      .catch(() => {
        setNotFound(true);
        setLoading(false);
      });
  }, [slug]);

  if (loading) {
    return (
      <main>
        <div className="section-wrapper" style={{ padding: '3rem 1rem', textAlign: 'center' }}>
          <p style={{ color: 'var(--text-muted)', fontWeight: 700 }}>Memuat detail anime...</p>
        </div>
      </main>
    );
  }

  if (notFound || !anime) {
    return (
      <main>
        <div className="section-wrapper" style={{ padding: '3rem 1rem', textAlign: 'center' }}>
          <h1>Anime tidak ditemukan</h1>
          <Link to="/" className="btn-download" style={{ marginTop: '1rem', display: 'inline-block' }}>
            Kembali ke Beranda
          </Link>
        </div>
      </main>
    );
  }

  return (
    <main>
      <div className="section-wrapper">
        <div className="anime-detail-header">
          <div className="detail-poster">
            <img
              src={anime.thumb ? `/api/img?url=${encodeURIComponent(anime.thumb)}` : '/placeholder.svg'}
              alt={anime.title}
            />
          </div>

          <div className="detail-info">
            <h1 className="detail-title">{anime.title}</h1>

            <div style={{ margin: '0.75rem 0 1rem' }}>
              <BookmarkButton anime={{ ...anime, slug }} />
            </div>

            {anime.genres && anime.genres.length > 0 && (
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: '0.4rem', marginBottom: '1rem' }}>
                {anime.genres.map((g, i) => (
                  <Link
                    key={i}
                    to={`/genres/${g.toLowerCase().replace(/\s+/g, '-')}`}
                    className="btn-mirror"
                    style={{ fontSize: '0.75rem', padding: '0.25rem 0.6rem' }}
                  >
                    {g}
                  </Link>
                ))}
              </div>
            )}

            <div className="info-grid">
              {Object.entries(anime.info || {}).map(([k, v]) => (
                <div key={k} className="info-item">
                  <span className="info-label" style={{ textTransform: 'capitalize' }}>
                    {k}:
                  </span>{' '}
                  <span className="info-value">{v}</span>
                </div>
              ))}
            </div>

            {anime.sinopsis && <SynopsisBox htmlContent={anime.sinopsis} />}

            {anime.batchSlug && (
              <div style={{ marginTop: '1rem' }}>
                <Link to={`/batch/${anime.batchSlug}`} className="btn-download">
                  📦 Download Batch (Otakudesu)
                </Link>
              </div>
            )}
          </div>
        </div>

        <KusonimeBatchLink animeTitle={anime.title} />

        <div className="episode-list-box" style={{ marginTop: '2rem' }}>
          <h2 className="section-title">Daftar Episode ({(anime.episodes || []).length})</h2>
          {(anime.episodes || []).length === 0 ? (
            <p style={{ color: 'var(--text-muted)' }}>Belum ada episode tersedia.</p>
          ) : (
            <div className="episode-list">
              {anime.episodes.map((ep, idx) => (
                <Link key={ep.slug || idx} to={`/episode/${ep.slug}`} className="episode-item">
                  <span className="ep-title">{ep.title}</span>
                  {ep.date && <span className="ep-date">{ep.date}</span>}
                </Link>
              ))}
            </div>
          )}
        </div>
      </div>
    </main>
  );
}
