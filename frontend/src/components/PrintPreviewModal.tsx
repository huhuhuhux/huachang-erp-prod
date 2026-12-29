import { appMessage as message } from '../utils/messageBridge';
import { Button, Modal, Space, Tag } from 'antd';
import { PrinterOutlined } from '@ant-design/icons';
import { api } from '../api/client';

export interface PrintColumn {
  title: string;
  key: string;
  width?: string;
}

export interface PrintDocData {
  companyName: string;
  docTitle: string;
  qrCode: string;
  version?: string;
  docNo: string;
  date: string;
  meta: Array<{ label: string; value: string }>;
  columns: PrintColumn[];
  rows: Array<Record<string, unknown>>;
  footerNote?: string;
  signatures?: Array<{ label: string; value: string }>;
}

interface PrintPreviewModalProps {
  open: boolean;
  onClose: () => void;
  doc?: PrintDocData | null;
  docs?: PrintDocData[] | null;
}

/** HTML 转义，防止打印窗口 HTML 注入 / XSS */
function escapeHtml(raw: unknown): string {
  return String(raw ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function buildDocHtml(doc: PrintDocData): string {
  const metaHtml = (doc.meta || [])
    .map((m) => `<div><span class="lbl">${escapeHtml(m.label)}：</span><span>${escapeHtml(m.value || '-')}</span></div>`)
    .join('');
  const thHtml = (doc.columns || [])
    .map((c) => `<th style="${c.width ? `width:${escapeHtml(c.width)}` : ''}">${escapeHtml(c.title)}</th>`)
    .join('');
  const tbodyHtml = (doc.rows || []).length
    ? (doc.rows || [])
        .map((r) => `<tr>${(doc.columns || []).map((c) => `<td>${escapeHtml(r[c.key] ?? '')}</td>`).join('')}</tr>`)
        .join('')
    : `<tr><td colspan="${Math.max((doc.columns || []).length, 1)}" style="text-align:center;color:#64748b;">暂无明细记录</td></tr>`;
  const sigHtml = (doc.signatures || [])
    .map((s) => `<div><strong>${escapeHtml(s.label)}：</strong><span>${escapeHtml(s.value || '____________')}</span></div>`)
    .join('');

  return `<div class="hc-page">
    <div class="header">
      <div class="qr">${escapeHtml(doc.qrCode)} · ${escapeHtml(doc.version || 'A/0')}</div>
      <div class="company">${escapeHtml(doc.companyName)}</div>
      <div class="title">${escapeHtml(doc.docTitle)}</div>
    </div>
    <div class="meta">
      <div><span class="lbl">单据编号：</span><span>${escapeHtml(doc.docNo)}</span></div>
      <div><span class="lbl">日期：</span><span>${escapeHtml(doc.date)}</span></div>
      ${metaHtml}
    </div>
    <table><thead><tr>${thHtml}</tr></thead><tbody>${tbodyHtml}</tbody></table>
    ${doc.footerNote ? `<div class="note">${escapeHtml(doc.footerNote)}</div>` : ''}
    <div class="sigs">${sigHtml}</div>
  </div>`;
}

/** 快捷从后端数据库渲染真实 QR 单据并交给预览弹窗 */
export async function fetchRealPrintDoc(qrCode: string, docId?: string): Promise<PrintDocData | null> {
  try {
    const qs = docId ? `?doc_id=${encodeURIComponent(docId)}` : '';
    return await api.get<PrintDocData>(`/api/print/render/${encodeURIComponent(qrCode)}${qs}`);
  } catch (e: any) {
    message.error(e?.message || `加载打印单据 ${qrCode} 失败`);
    return null;
  }
}

/** 零重启动态 HTML/CSS @media print 华畅标准单据打印预览弹窗（支持单张与批量连续打印） */
export function PrintPreviewModal({ open, onClose, doc, docs }: PrintPreviewModalProps) {
  const list: PrintDocData[] = docs && docs.length > 0 ? docs : doc ? [doc] : [];
  if (list.length === 0) return null;
  const first = list[0];

  const doPrint = () => {
    const win = window.open('', '_blank', 'width=980,height=740');
    if (!win) {
      window.print();
      return;
    }
    const bodyHtml = list
      .map((d, idx) => `${buildDocHtml(d)}${idx < list.length - 1 ? '<div class="hc-page-break"></div>' : ''}`)
      .join('');

    win.document.write(`<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><title>${escapeHtml(first.docTitle)}${list.length > 1 ? ` (批量 ${list.length} 份)` : ` - ${escapeHtml(first.docNo)}`}</title>
      <style>
        body { font-family: "Microsoft YaHei", "PingFang SC", sans-serif; color: #111; padding: 18px 26px; margin: 0; }
        .hc-page { padding: 8px 0 18px; }
        .header { text-align: center; border-bottom: 2px solid #0f6e8c; padding-bottom: 8px; margin-bottom: 12px; position: relative; }
        .qr { position: absolute; right: 0; top: 0; font-size: 12px; color: #475569; border: 1px solid #cbd5e1; padding: 2px 8px; border-radius: 4px; }
        .company { font-size: 18px; font-weight: 700; letter-spacing: 1px; }
        .title { font-size: 16px; font-weight: 600; margin-top: 4px; }
        .meta { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px 16px; font-size: 12.5px; margin-bottom: 12px; }
        .lbl { color: #475569; font-weight: 600; }
        table { width: 100%; border-collapse: collapse; font-size: 12px; }
        th, td { border: 1px solid #334155; padding: 6px 8px; text-align: left; }
        th { background: #f1f5f9; font-weight: 600; }
        .sigs { display: flex; justify-content: space-between; margin-top: 22px; font-size: 13px; }
        .note { margin-top: 12px; font-size: 11.5px; color: #475569; }
        .hc-page-break { border-bottom: 1px dashed #cbd5e1; margin: 18px 0; }
        @media print {
          body { padding: 6px; }
          .hc-page-break { border: none; margin: 0; page-break-after: always; }
          @page { size: A4 landscape; margin: 12mm; }
        }
      </style></head><body>${bodyHtml}
      <script>window.onload = () => { window.print(); };</script>
      </body></html>`);
    win.document.close();
  };

  return (
    <Modal
      open={open}
      onCancel={onClose}
      width={940}
      title={
        <Space>
          <span>打印预览：{first.docTitle}</span>
          <Tag color="cyan">{first.qrCode}</Tag>
          {list.length > 1 ? <Tag color="purple">批量共 {list.length} 份</Tag> : <Tag color="blue">{first.docNo}</Tag>}
        </Space>
      }
      footer={[
        <Button key="close" onClick={onClose}>关闭</Button>,
        <Button key="print" type="primary" icon={<PrinterOutlined />} onClick={doPrint}>
          {list.length > 1 ? `连续打印全部 ${list.length} 份 / 导出 PDF` : '立即打印 / 导出 PDF'}
        </Button>,
      ]}
    >
      <div style={{ maxHeight: 540, overflowY: 'auto' }}>
        {list.map((d, idx) => (
          <div
            key={`${d.qrCode}-${d.docNo}-${idx}`}
            style={{
              border: '1px solid #cbd5e1',
              borderRadius: 8,
              padding: 20,
              background: '#fff',
              marginBottom: idx < list.length - 1 ? 16 : 0,
            }}
          >
            <div style={{ textAlign: 'center', borderBottom: '2px solid #0f6e8c', paddingBottom: 8, marginBottom: 14, position: 'relative' }}>
              <Tag style={{ position: 'absolute', right: 0, top: 0 }}>{d.qrCode} · {d.version || 'A/0'}</Tag>
              <div style={{ fontSize: 18, fontWeight: 700, color: '#0f172a' }}>{d.companyName}</div>
              <div style={{ fontSize: 15, fontWeight: 600, marginTop: 4 }}>{d.docTitle}</div>
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: '6px 16px', fontSize: 12.5, marginBottom: 14 }}>
              <div><strong>单据编号：</strong>{d.docNo}</div>
              <div><strong>日期：</strong>{d.date}</div>
              {(d.meta || []).map((m) => (
                <div key={m.label}><strong>{m.label}：</strong>{m.value || '-'}</div>
              ))}
            </div>
            <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 12 }}>
              <thead>
                <tr>
                  {(d.columns || []).map((c) => (
                    <th key={c.key} style={{ border: '1px solid #475569', padding: '6px 8px', background: '#f1f5f9', textAlign: 'left' }}>
                      {c.title}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {(d.rows || []).length === 0 ? (
                  <tr>
                    <td colSpan={Math.max((d.columns || []).length, 1)} style={{ border: '1px solid #64748b', padding: 12, textAlign: 'center', color: '#64748b' }}>
                      暂无真实明细数据
                    </td>
                  </tr>
                ) : (
                  (d.rows || []).map((r, i) => (
                    <tr key={i}>
                      {(d.columns || []).map((c) => (
                        <td key={c.key} style={{ border: '1px solid #64748b', padding: '6px 8px' }}>
                          {String(r[c.key] ?? '')}
                        </td>
                      ))}
                    </tr>
                  ))
                )}
              </tbody>
            </table>
            {d.footerNote && <div style={{ marginTop: 10, fontSize: 11.5, color: '#475569' }}>{d.footerNote}</div>}
            <div style={{ display: 'flex', justifyContent: 'space-between', marginTop: 22, fontSize: 13 }}>
              {(d.signatures || []).map((s) => (
                <div key={s.label}><strong>{s.label}：</strong>{s.value || '____________'}</div>
              ))}
            </div>
          </div>
        ))}
      </div>
    </Modal>
  );
}
