import { useState, useEffect, useRef } from 'react';
import { Link } from 'react-router-dom';

const DAYS = ['Senin', 'Selasa', 'Rabu', 'Kamis', 'Jumat', 'Sabtu', 'Minggu'];

export default function JadwalPage() {
  const [tab, setTab] = useState('anilist');
  const [jadwal, setJadwal] = useState({});
  const [jadwalWaktu, setJadwalWaktu] = useState({});
  const [loading, setLoading] = useState(true);
  const tabsRef = useRef(null);

  useEffect(() => {
    const el = tabsRef.current;
    if (!el) return;
    const onChange = (e) => {
      const idx = e.detail?.index ?? 0;
      setTab(idx === 0 ? 'anilist' : 'otakudesu');
    };
    el.addEventListener('change', onChange);
    return () => el.removeEventListener('change', onChange);
  }, []);

  useEffect(() => {
    Promise.allSettled([
      fetch('/api/jadwal-waktu').then((r) => (r.ok ? r.json() : {})),
      fetch('/api/jadwal').then((r) => (r.ok ? r.json() : {})),
    ]).then(([wRes, jRes]) => {
      if (wRes.status === 'fulfilled') setJadwalWaktu(wRes.value || {});
      if (jRes.status === 'fulfilled') setJadwal(jRes.value || {});
      setLoading(false);
    });
  }, []);

  return (
    <main>
      <div className="section-wrapper">
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: '1rem', marginBottom: '1.25rem' }}>
          <h1 className="section-title" style={{ margin: 0 }}>Jadwal Rilis Anime</h1>
          <sakuga-tabs ref={tabsRef} label="Jadwal">
            <option value="anilist">Waktu Tayang (WIB)</option>
            <option value="otakudesu">Rilis Sub Indo</option>
          </sakuga-tabs>
        </div>

        {loading ? (
          <p style={{ color: 'var(--text-muted)' }}>Memuat jadwal rilis...</p>
        ) : tab === 'anilist' ? (
          <div style={{ display: 'grid', gap: '1.5rem' }}>
            {DAYS.map((day) => {
              const items = jadwalWaktu[day] || [];
              if (items.length === 0) return null;
              return (
                <div key={day} style={{ background: 'var(--bg-card)', border: 'var(--border-brutal)', boxShadow: 'var(--shadow-brutal)', borderRadius: '10px', padding: '1rem' }}>
                  <h2 style={{ color: 'var(--color-turquoise)', marginBottom: '0.75rem', fontSize: '1.1rem' }}>{day}</h2>
                  <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(240px, 1fr))', gap: '0.75rem' }}>
                    {items.map((item, idx) => (
                      <Link
                        key={item.malId || idx}
                        to={`/search?q=${encodeURIComponent(item.title)}`}
                        className="btn-download"
                        style={{ display: 'flex', alignItems: 'center', gap: '0.75rem', padding: '0.6rem' }}
                      >
                        {item.thumb && (
                          <img
                            src={item.thumb}
                            alt={item.title}
                            style={{ width: '44px', height: '62px', objectFit: 'cover', borderRadius: '6px', flexShrink: 0 }}
                            loading="lazy"
                          />
                        )}
                        <div style={{ minWidth: 0 }}>
                          <div style={{ fontWeight: 700, fontSize: '0.85rem', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                            {item.title}
                          </div>
                          <div style={{ fontSize: '0.75rem', color: 'var(--color-yellow)', marginTop: '0.2rem' }}>
                            🕒 {item.time} WIB {item.episodes ? `• Ep ${item.episodes}` : ''}
                          </div>
                        </div>
                      </Link>
                    ))}
                  </div>
                </div>
              );
            })}
          </div>
        ) : (
          <div style={{ display: 'grid', gap: '1.5rem' }}>
            {Object.entries(jadwal).map(([day, items]) => (
              <div key={day} style={{ background: 'var(--bg-card)', border: 'var(--border-brutal)', boxShadow: 'var(--shadow-brutal)', borderRadius: '10px', padding: '1rem' }}>
                <h2 style={{ color: 'var(--color-accent)', marginBottom: '0.75rem', fontSize: '1.1rem' }}>{day}</h2>
                <div style={{ display: 'flex', flexWrap: 'wrap', gap: '0.5rem' }}>
                  {(items || []).map((item, idx) => (
                    <Link key={item.slug || idx} to={`/anime/${item.slug}`} className="btn-mirror">
                      {item.title}
                    </Link>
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
