# 华畅医疗 GSP/ERP — 从金博非正式账套 (KingboxQXWCS) 全量幂等导入脚本
# 用途：将金博非正式账套中配置好的人员、15条审批流程(30节点)、25家厂家、405种器械、
#       389条经营范围、4021条税收编码、160个会计科目、以及演示往来/批次库存/采购订单导入本系统。
$ErrorActionPreference = 'Stop'

$sqlServerConnStr = 'Server=DESKTOP-OS0MQL1;Database=KingboxQXWCS;Integrated Security=True'
$psql = 'D:\tool\pgsql\bin\psql.exe'
$env:PGPASSWORD = 'postgres'
$tmpDir = 'C:\Users\Administrator\.gemini\antigravity\brain\a622477a-2c0c-4084-8530-ce393e2148b3\scratch\jinbo_import'
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null

function Esc([object]$v, [int]$maxLen = 0) {
    if ($null -eq $v -or $v -is [DBNull]) { return 'NULL' }
    $s = "$v".Trim()
    if ($s -eq '') { return 'NULL' }
    if ($maxLen -gt 0 -and $s.Length -gt $maxLen) { $s = $s.Substring(0, $maxLen) }
    return "'" + ($s -replace "'", "''") + "'"
}

function EscReq([object]$v, [string]$fallback, [int]$maxLen = 0) {
    if ($null -eq $v -or $v -is [DBNull]) { return "'" + ($fallback -replace "'", "''") + "'" }
    $s = "$v".Trim()
    if ($s -eq '') { return "'" + ($fallback -replace "'", "''") + "'" }
    if ($maxLen -gt 0 -and $s.Length -gt $maxLen) { $s = $s.Substring(0, $maxLen) }
    return "'" + ($s -replace "'", "''") + "'"
}

function EscDate([object]$v) {
    if ($null -eq $v -or $v -is [DBNull]) { return 'NULL' }
    try {
        $d = [datetime]$v
        if ($d.Year -lt 1950 -or $d.Year -gt 2099) { return 'NULL' }
        return "'" + $d.ToString('yyyy-MM-dd') + "'"
    } catch { return 'NULL' }
}

function EscNum([object]$v, [decimal]$fallback = 0) {
    if ($null -eq $v -or $v -is [DBNull]) { return $fallback.ToString([System.Globalization.CultureInfo]::InvariantCulture) }
    $s = "$v".Trim()
    if ($s -eq '') { return $fallback.ToString([System.Globalization.CultureInfo]::InvariantCulture) }
    try {
        $d = [decimal]$s
        return $d.ToString([System.Globalization.CultureInfo]::InvariantCulture)
    } catch { return $fallback.ToString([System.Globalization.CultureInfo]::InvariantCulture) }
}

function Read-Table($conn, [string]$sql) {
    $da = New-Object System.Data.SqlClient.SqlDataAdapter($sql, $conn)
    $dt = New-Object System.Data.DataTable
    [void]$da.Fill($dt)
    return ,$dt
}

Write-Host '[1/5] 正在连接金博非正式账套 (KingboxQXWCS)...' -ForegroundColor Cyan
$conn = New-Object System.Data.SqlClient.SqlConnection($sqlServerConnStr)
$conn.Open()

$dtWork = Read-Table $conn "SELECT WORKCODE, WORKNAME, TREECODEPART, TREENAMEPART, TREECODEGWEI, TREENAMEGWEI, DATEIN, ISFHR, DUTY, POST, STOPPED FROM INFO_WORK ORDER BY WORKCODE"
$dtWfSet = Read-Table $conn "SELECT BILLCODE, FLOWNAME, XORDER, TREECODEGWEI, TREENAMEGWEI, FLOWMEMO FROM WORKFLOW_SET ORDER BY BILLCODE, XORDER"
$dtFact = Read-Table $conn "SELECT FACTCODE, FACTNAME, XPERMIT, XXKZXD, XLICENCE, XADDR, XMEMO FROM INFO_FACT ORDER BY FACTCODE"
$dtGood = Read-Table $conn "SELECT GOODCODE, GOODNAME, ZJMCODE, GOODTYPE, GOOD_02, BASEUNIT, GOODUNIT, GOOD_03, WTSCQY, GOOD_04, PIWH_TERM, PIWH_YJTS, GOOD_ZCR, XPERMIT, XXKZXD, CHUCANGTJ, XYJTS, GOOD_TERM, GOOD_09, BZGG, GOOD_14, GOOD_KUQU, XZLBZ, SYZHGNZZ, XNBZCL, JINGYFW, GLJBCODE, QXFLTYPE, TAXCODE, XDICODE, GOODPI0, GOODPO1, JHXTAXR, XQJSTS, YANGHUTYPE, YANGHUZQ, YHYJDAY, YSSC, UQXTXMCODE, PACKLEVEL, PACKNEXTNUM, PACKNEXTFALG, BQYXQPY, GOOD_10 FROM INFO_GOOD WHERE ISNULL(GOODCODE,'') <> '' ORDER BY GOODCODE"
$dtJyfw = Read-Table $conn "SELECT JYFWCODE, JYFWNAME, JINGYFWLB FROM INFO_JYFW WHERE ISNULL(JYFWCODE,'') <> '' ORDER BY JYFWCODE"
$dtTax  = Read-Table $conn "SELECT TAXCODE, TAXNAME, EXPLAIN, KEYNAME FROM INFO_TAXCODE WHERE ISNULL(TAXCODE,'') <> '' ORDER BY TAXCODE"
$dtKemu = Read-Table $conn "SELECT KEMUCODE, KEMUNAME, XJORD FROM INFO_KEMU WHERE ISNULL(KEMUCODE,'') <> '' AND ISNULL(XISDELETED, 0) = 0 ORDER BY KEMUCODE"
$dtSupp = Read-Table $conn "SELECT SUPPCODE, SUPPNAME, ZJMCODE, XADDR, CNKUADDR, XTEL, XFAX, XPOST, LXRXM, XMASTER, XQYZLFZR, XLICENCE, XYYZZD, XPERMIT, XXKZXD, XZSBH, XGSMPD, XZLXYD, XSHXYDM, BANKNAME, BANKNO, KHRMCNAME, XYWLXR, XYWLXRTEL, XYWLXRSFZH, XYWYLXRXQ, JINGYFW, SUPP_01 FROM INFO_SUPP WHERE ISNULL(SUPPCODE,'') <> '' ORDER BY SUPPCODE"
$dtClnt = Read-Table $conn "SELECT CLNTCODE, CLNTNAME, ZJMCODE, XADDR, CNKUADDR, XTEL, XFAX, XPOST, LXRXM, XMASTER, XQYZLFZR, XLICENCE, XYYZZD, XPERMIT, XXKZXD, XGSPRZZSBH, XGSMPD, XYLJGZYXKZH, XYLJGZYXKXQ, XKZMWJBABH, XSHXYDM, XYWLXR, XYWLXRTEL, XYWLXRSFZH, XYWYLXRXQ, JINGYFW, CLNT_01 FROM INFO_CLNT WHERE ISNULL(CLNTCODE,'') <> '' ORDER BY CLNTCODE"
$dtKc   = Read-Table $conn "SELECT GOODCODE, GOODNAME, GOO2CODE, GOO2_01, GOO2_02, GOO3CODE, CNKUCODE, NQUAT, NPRIC, SUPPCODE FROM GOODKC WHERE ISNULL(GOO2CODE,'') <> '' AND ISNULL(NQUAT, 0) > 0 ORDER BY GOODCODE, GOO2CODE"
$dtJhddH = Read-Table $conn "SELECT BILLNONO, BILL_NO, XDATE, SUPPCODE, SUPPNAME, WORKNAME, HE_ALLP, BILL_HE, XNOTE FROM JHDD_H WHERE ISNULL(SUPPCODE,'') <> '' ORDER BY BILL_NO"
$dtJhddB = Read-Table $conn "SELECT BILLNONO, GOODCODE, XQUAT, XPRIC, XALLP, XTAXR, XMEMO FROM JHDD_B WHERE ISNULL(GOODCODE,'') <> ''"
$dtGprSupp = Read-Table $conn "SELECT * FROM GPR_SUPP"
$dtUserInfo = Read-Table $conn "SELECT TOP 1 XNAME, XNSNO, XKFYH, XYHZH, XTELE, XADDR, XWORK FROM S_S_USERINFO"
$conn.Close()

Write-Host ("[2/5] 已读取金博源数据: 员工={0}, 审批节点={1}, 厂家={2}, 器械={3}, 经营范围={4}, 税收编码={5}, 会计科目={6}, 供商={7}, 客户={8}, 库存批={9}, 采购单={10}" -f `
    $dtWork.Rows.Count, $dtWfSet.Rows.Count, $dtFact.Rows.Count, $dtGood.Rows.Count, $dtJyfw.Rows.Count, $dtTax.Rows.Count, $dtKemu.Rows.Count, $dtSupp.Rows.Count, $dtClnt.Rows.Count, $dtKc.Rows.Count, $dtJhddH.Rows.Count) -ForegroundColor Green

# ===== 生成公共配置与基础主数据 SQL（写入 prod 与 demo 双库） =====
$sbCommon = New-Object System.Text.StringBuilder
[void]$sbCommon.AppendLine("BEGIN;")

# 1. 更新华畅 9 位真实员工完整档案（入职日期、复核人标志、岗位职责、所属公司）
foreach ($r in $dtWork.Rows) {
    $wc = "$($r['WORKCODE'])".Trim()
    if ($wc -notmatch '^001[1-9]$') { continue }
    $hd = EscDate $r['DATEIN']
    $isfhr = if ($r['ISFHR'] -eq $true -or "$($r['ISFHR'])" -eq '1') { 'TRUE' } else { 'FALSE' }
    $duty = Esc $r['DUTY']
    [void]$sbCommon.AppendLine("UPDATE users SET company_name='深圳市华畅医疗创新有限公司', hire_date=COALESCE($hd, hire_date), is_reviewer=$isfhr, remark=COALESCE($duty, remark), updated_at=NOW() WHERE employee_no='$wc';")
}

# 2. 幂等补充金博其余 4 条审批流定义 + 同步全部 15 条流程 30 个精准审批节点
$extraDefs = @(
    @('PURCHASE_INSPECTION', '采购验收入库复核 (JHRK)', 'QR-007', '金博 JHRK 购进验收入库质量复核流程'),
    @('SALES_OUTBOUND',      '销售出库复核审批 (XSCK)', 'QR-006/012', '金博 XSCK 随货同行与出库复核流程'),
    @('SUPPLIER_EVALUATION', '供货单位质量评审 (SUQA)', 'QR-011', '金博 SUQA 供方年度质量评价流程'),
    @('SALES_RETURN',        '销售退回验收签批 (XSTH)', 'QR-043', '金博 XSTH 销后退回质量审批流程')
)
foreach ($d in $extraDefs) {
    [void]$sbCommon.AppendLine("INSERT INTO workflow_definitions (id, doc_type, doc_name, qr_code, is_enabled, auto_pass_when_empty, description) VALUES (gen_random_uuid(), '$($d[0])', '$($d[1])', '$($d[2])', TRUE, TRUE, '$($d[3])') ON CONFLICT (doc_type) DO NOTHING;")
}

$billMap = @{
    'GOOD' = @('FIRST_PRODUCT')
    'SUPP' = @('FIRST_SUPPLIER')
    'CLNT' = @('FIRST_CUSTOMER')
    'CHYS' = @('FIRST_CARRIER')
    'JHDD' = @('PURCHASE_ORDER')
    'XSDD' = @('SALES_ORDER')
    'XTSQ' = @('SALES_RETURN_APPLY')
    'ZLYC' = @('QUALITY_HOLD')
    'BSSQ' = @('DISPOSAL')
    'KCDB' = @('TRANSFER', 'TRANSFER_APPLY')
    'JHRK' = @('PURCHASE_INSPECTION')
    'XSCK' = @('SALES_OUTBOUND')
    'SUQA' = @('SUPPLIER_EVALUATION')
    'XSTH' = @('SALES_RETURN')
    'JHTH' = @('PURCHASE_RETURN_APPLY')
}
$posMap = @{
    '01' = 'POS-GM'
    '02' = 'POS-QD'
    '03' = 'POS-QM'
    '04' = 'POS-INSP'
    '05' = 'POS-IT'
    '06' = 'POS-BUYER'
    '07' = 'POS-WH'
    '08' = 'POS-SALES'
    '09' = 'POS-HR'
    '10' = 'POS-SUPER'
}

# 先清空待同步的 16 个 doc_type 的旧节点，再按金博 WORKFLOW_SET 精准写入
$allDocTypes = ($billMap.Values | ForEach-Object { $_ }) | Select-Object -Unique
$inList = ($allDocTypes | ForEach-Object { "'$_'" }) -join ','
[void]$sbCommon.AppendLine("DELETE FROM workflow_nodes WHERE definition_id IN (SELECT id FROM workflow_definitions WHERE doc_type IN ($inList));")

foreach ($r in $dtWfSet.Rows) {
    $bc = "$($r['BILLCODE'])".Trim()
    if (-not $billMap.ContainsKey($bc)) { continue }
    $gwei = "$($r['TREECODEGWEI'])".Trim()
    $posCode = if ($posMap.ContainsKey($gwei)) { $posMap[$gwei] } else { 'POS-QD' }
    $step = [int]$r['XORDER']
    $fname = "$($r['FLOWNAME'])".Trim()
    $fmemo = "$($r['FLOWMEMO'])".Trim()
    $nodeLabel = if ($fmemo -ne '') { "$fname ($fmemo)" } else { $fname }
    $nodeEsc = EscReq $nodeLabel $fname 95
    foreach ($dtTarget in $billMap[$bc]) {
        [void]$sbCommon.AppendLine(@"
INSERT INTO workflow_nodes (id, definition_id, step_order, node_name, approver_type, approver_id)
SELECT gen_random_uuid(), wd.id, $step, $nodeEsc, 'POSITION', p.id
FROM workflow_definitions wd, positions p
WHERE wd.doc_type = '$dtTarget' AND p.code = '$posCode';
"@)
    }
}

# 3. 导入 389 条医疗器械经营范围分类 (INFO_JYFW -> dict_items)
$idx = 100
foreach ($r in $dtJyfw.Rows) {
    $code = "$($r['JYFWCODE'])".Trim()
    $name = "$($r['JYFWNAME'])".Trim()
    $lb = "$($r['JINGYFWLB'])".Trim()
    $label = if ($lb -ne '') { "[$lb] $name" } else { $name }
    $idx++
    [void]$sbCommon.AppendLine(@"
INSERT INTO dict_items (id, dict_id, item_code, item_label, sort_order, is_active)
SELECT gen_random_uuid(), d.id, $(EscReq $code "FW-$idx"), $(EscReq $label $code), $idx, TRUE
FROM dicts d WHERE d.code = 'business_scope'
ON CONFLICT (dict_id, item_code) DO UPDATE SET item_label = EXCLUDED.item_label;
"@)
}

# 4. 导入 4,021 条标准税收分类编码 (INFO_TAXCODE -> tax_codes)
foreach ($r in $dtTax.Rows) {
    $tc = "$($r['TAXCODE'])".Trim()
    $tn = "$($r['TAXNAME'])".Trim()
    $kn = Esc $r['KEYNAME'] 75
    $ex = Esc $r['EXPLAIN']
    [void]$sbCommon.AppendLine("INSERT INTO tax_codes (id, code, name, short_name, default_tax_rate, description) VALUES (gen_random_uuid(), $(EscReq $tc 'TAX' 38), $(EscReq $tn $tc 180), $kn, 13.00, $ex) ON CONFLICT (code) DO NOTHING;")
}

# 5. 导入 160 个金博会计科目 (INFO_KEMU -> fin_accounts)
foreach ($r in $dtKemu.Rows) {
    $kc = "$($r['KEMUCODE'])".Trim()
    $kn = "$($r['KEMUNAME'])".Trim()
    $dir = if ("$($r['XJORD'])".Trim() -eq '贷') { 'CREDIT' } else { 'DEBIT' }
    $cat = switch -Regex ($kc) {
        '^1' { 'ASSET' }
        '^2' { 'LIABILITY' }
        '^3' { 'ASSET' }
        '^4' { 'EQUITY' }
        '^5' { 'COST' }
        '^60|^61|^63' { 'INCOME' }
        default { 'EXPENSE' }
    }
    $lvl = if ($kc.Length -le 4) { 1 } elseif ($kc.Length -le 6) { 2 } else { 3 }
    [void]$sbCommon.AppendLine("INSERT INTO fin_accounts (id, code, name, category, balance_direction, level_no, opening_balance, is_active) VALUES (gen_random_uuid(), $(EscReq $kc '9999'), $(EscReq $kn $kc), '$cat', '$dir', $lvl, 0, TRUE) ON CONFLICT (code) DO NOTHING;")
}

# 6. 导入 25 家生产厂家 (INFO_FACT -> manufacturers)
foreach ($r in $dtFact.Rows) {
    $fc = "$($r['FACTCODE'])".Trim()
    $fn = "$($r['FACTNAME'])".Trim()
    if ($fc -eq '' -or $fn -eq '') { continue }
    $code = "JB-F-$fc"
    [void]$sbCommon.AppendLine("INSERT INTO manufacturers (id, code, name, short_name, address, license_no, license_expiry, credit_code, first_business_status, remark, is_active) VALUES (gen_random_uuid(), $(EscReq $code $fc), $(EscReq $fn $code), $(EscReq $fn $code), $(Esc $r['XADDR']), $(Esc $r['XPERMIT']), $(EscDate $r['XXKZXD']), $(Esc $r['XLICENCE']), 'APPROVED', $(Esc $r['XMEMO']), TRUE) ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name, license_no = COALESCE(EXCLUDED.license_no, manufacturers.license_no);")
}

# 7. 导入 405 种真实医疗器械品种 (INFO_GOOD -> products)
foreach ($r in $dtGood.Rows) {
    $gc = "$($r['GOODCODE'])".Trim()
    $gn = "$($r['GOODNAME'])".Trim()
    if ($gc -eq '' -or $gn -eq '') { continue }
    $zjm = Esc $r['ZJMCODE']
    $spec = Esc $r['GOODTYPE']
    $model = Esc $r['GOOD_02']
    $unit = EscReq $r['BASEUNIT'] '个'
    $factName = "$($r['GOOD_03'])".Trim()
    $mfgSub = if ($factName -ne '') { "(SELECT id FROM manufacturers WHERE name = $(EscReq $factName '') LIMIT 1)" } else { 'NULL' }
    $regNo = Esc $r['GOOD_04']
    $regExp = EscDate $r['PIWH_TERM']
    $zcr = Esc $r['GOOD_ZCR']
    $wtsc = Esc $r['WTSCQY']
    $xperm = Esc $r['XPERMIT']
    $ccRaw = "$($r['CHUCANGTJ'])".Trim()
    $storageCond = if ($ccRaw -match '冷|2-8|2~8') { 'COLD' } elseif ($ccRaw -match '冻') { 'FROZEN' } elseif ($ccRaw -match '阴凉') { 'COOL' } else { 'NORMAL' }
    $isCold = if ($storageCond -eq 'COLD' -or $storageCond -eq 'FROZEN') { 'TRUE' } else { 'FALSE' }
    $warnDays = [int](EscNum $r['XYJTS'] 180)
    if ($warnDays -le 0) { $warnDays = 180 }
    $termMonths = [int](EscNum $r['GOOD_TERM'] 24)
    if ($termMonths -le 0) { $termMonths = 24 }
    $mcRaw = "$($r['GLJBCODE'])".Trim()
    $manageClass = if ($mcRaw -match '三|3|III') { 'III' } elseif ($mcRaw -match '一|1|I') { 'I' } else { 'II' }
    $inP = EscNum $r['GOODPI0'] 0
    $ouP = EscNum $r['GOODPO1'] 0
    $taxR = EscNum $r['JHXTAXR'] 13
    if ([decimal]$taxR -le 0) { $taxR = '13' }
    $isKeyM = if ("$($r['YANGHUTYPE'])" -match '重点|是|1|True') { 'TRUE' } else { 'FALSE' }

    [void]$sbCommon.AppendLine(@"
INSERT INTO products (
    id, code, name, pinyin_code, spec, model, unit, manufacturer_id, registrant_name, contract_manufacturer,
    reg_cert_no, reg_cert_expiry, mfg_license_no, mfg_license_expiry, storage_condition, is_cold_chain, is_key_maintenance, expiry_near_days,
    shelf_life_months, barcode, pack_spec, default_bin_code, default_zone_name, quality_standard,
    intended_use, inner_pack_material, business_scope, manage_class, device_type, tax_code, di_code,
    default_tax_rate, purchase_price, sale_price, first_business_status, remark, is_active
) VALUES (
    gen_random_uuid(), $(EscReq $gc 'HC'), $(EscReq $gn $gc), $zjm, $spec, $model, $unit, $mfgSub, $zcr, $wtsc,
    $regNo, $regExp, $xperm, $(EscDate $r['XXKZXD']), '$storageCond', $isCold, $isKeyM, $warnDays,
    $termMonths, $(Esc $r['GOOD_09']), $(Esc $r['BZGG']), $(Esc $r['GOOD_14']), $(Esc $r['GOOD_KUQU']), $(Esc $r['XZLBZ']),
    $(Esc $r['SYZHGNZZ']), $(Esc $r['XNBZCL']), $(Esc $r['JINGYFW'] 290), '$manageClass', $(EscReq $r['QXFLTYPE'] '普通器械'), $(Esc $r['TAXCODE']), $(Esc $r['XDICODE']),
    $taxR, $inP, $ouP, 'APPROVED', $(Esc $r['GOOD_10']), TRUE
) ON CONFLICT (code) DO UPDATE SET
    name = EXCLUDED.name,
    pinyin_code = COALESCE(EXCLUDED.pinyin_code, products.pinyin_code),
    spec = COALESCE(EXCLUDED.spec, products.spec),
    model = COALESCE(EXCLUDED.model, products.model),
    reg_cert_no = COALESCE(EXCLUDED.reg_cert_no, products.reg_cert_no),
    storage_condition = EXCLUDED.storage_condition,
    is_cold_chain = EXCLUDED.is_cold_chain,
    expiry_near_days = EXCLUDED.expiry_near_days;
"@)
}

# 8. 同步企业抬头与 180 天近效期/过期拦截系统参数
if ($dtUserInfo.Rows.Count -gt 0) {
    $u0 = $dtUserInfo.Rows[0]
    [void]$sbCommon.AppendLine("UPDATE company_profile SET company_name='深圳市华畅医疗创新有限公司', bank_name=COALESCE($(Esc $u0['XKFYH']), bank_name), bank_account=COALESCE($(Esc $u0['XYHZH']), bank_account), phone=COALESCE($(Esc $u0['XTELE']), phone), address=COALESCE($(Esc $u0['XADDR']), address), updated_at=NOW();")
}
[void]$sbCommon.AppendLine("UPDATE system_settings SET value = '180'::jsonb, updated_at=NOW() WHERE key = 'expiry_near_days';")
[void]$sbCommon.AppendLine("UPDATE system_settings SET value = 'true'::jsonb, updated_at=NOW() WHERE key = 'expiry_block_outbound';")
[void]$sbCommon.AppendLine("UPDATE system_settings SET value = 'true'::jsonb, updated_at=NOW() WHERE key = 'workflow_empty_auto_pass';")

[void]$sbCommon.AppendLine("COMMIT;")
$commonSqlFile = Join-Path $tmpDir 'jinbo_common_master.sql'
[System.IO.File]::WriteAllText($commonSqlFile, $sbCommon.ToString(), (New-Object System.Text.UTF8Encoding($false)))

# ===== 生成演示账套专属数据 SQL（仅写入 huachang_erp_demo：金博测试供商/客户/8个近效期过期批号/采购订单） =====
$sbDemo = New-Object System.Text.StringBuilder
[void]$sbDemo.AppendLine("BEGIN;")

# 1. 导入 3 家金博测试供应商
foreach ($r in $dtSupp.Rows) {
    $sc = "$($r['SUPPCODE'])".Trim()
    $sn = "$($r['SUPPNAME'])".Trim()
    $code = "JB-S-$sc"
    [void]$sbDemo.AppendLine("INSERT INTO suppliers (id, code, name, pinyin_code, credit_code, address, warehouse_address, contact_name, contact_phone, fax, postal_code, legal_rep, qa_director, biz_license_no, biz_license_expiry, med_license_no, med_license_expiry, gsp_cert_no, gsp_cert_expiry, quality_agreement_expiry, bank_name, bank_account, bank_account_name, sales_rep_name, sales_rep_phone, sales_rep_id_card, sales_rep_auth_expiry, business_scope, first_business_status, remark, is_active) VALUES (gen_random_uuid(), '$code', $(EscReq $sn $code), $(Esc $r['ZJMCODE']), $(Esc $r['XSHXYDM']), $(Esc $r['XADDR']), $(Esc $r['CNKUADDR']), $(Esc $r['LXRXM']), $(Esc $r['XTEL']), $(Esc $r['XFAX']), $(Esc $r['XPOST']), $(Esc $r['XMASTER']), $(Esc $r['XQYZLFZR']), $(Esc $r['XLICENCE']), $(EscDate $r['XYYZZD']), $(Esc $r['XPERMIT']), $(EscDate $r['XXKZXD']), $(Esc $r['XZSBH']), $(EscDate $r['XGSMPD']), $(EscDate $r['XZLXYD']), $(Esc $r['BANKNAME']), $(Esc $r['BANKNO']), $(Esc $r['KHRMCNAME']), $(Esc $r['XYWLXR']), $(Esc $r['XYWLXRTEL']), $(Esc $r['XYWLXRSFZH']), $(EscDate $r['XYWYLXRXQ']), $(Esc $r['JINGYFW'] 290), 'APPROVED', $(Esc $r['SUPP_01']), TRUE) ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name;")
}

# 2. 导入 2 家金博测试客户
foreach ($r in $dtClnt.Rows) {
    $cc = "$($r['CLNTCODE'])".Trim()
    $cn = "$($r['CLNTNAME'])".Trim()
    $code = "JB-C-$cc"
    $ctype = if ($cn -match '医院') { 'HOSPITAL' } else { 'DISTRIBUTOR' }
    [void]$sbDemo.AppendLine("INSERT INTO customers (id, code, name, pinyin_code, customer_type, credit_code, address, shipping_address, warehouse_address, contact_name, contact_phone, fax, postal_code, legal_rep, qa_director, biz_license_no, biz_license_expiry, med_license_no, med_license_expiry, gsp_cert_no, gsp_cert_expiry, medical_inst_license_no, medical_inst_license_expiry, filing_no, buyer_name, buyer_phone, buyer_id_card, buyer_auth_expiry, business_scope, first_business_status, remark, is_active) VALUES (gen_random_uuid(), '$code', $(EscReq $cn $code), $(Esc $r['ZJMCODE']), '$ctype', $(Esc $r['XSHXYDM']), $(Esc $r['XADDR']), $(Esc $r['XADDR']), $(Esc $r['CNKUADDR']), $(Esc $r['LXRXM']), $(Esc $r['XTEL']), $(Esc $r['XFAX']), $(Esc $r['XPOST']), $(Esc $r['XMASTER']), $(Esc $r['XQYZLFZR']), $(Esc $r['XLICENCE']), $(EscDate $r['XYYZZD']), $(Esc $r['XPERMIT']), $(EscDate $r['XXKZXD']), $(Esc $r['XGSPRZZSBH']), $(EscDate $r['XGSMPD']), $(Esc $r['XYLJGZYXKZH']), $(EscDate $r['XYLJGZYXKXQ']), $(Esc $r['XKZMWJBABH']), $(Esc $r['XYWLXR']), $(Esc $r['XYWLXRTEL']), $(Esc $r['XYWLXRSFZH']), $(EscDate $r['XYWYLXRXQ']), $(Esc $r['JINGYFW'] 290), 'APPROVED', $(Esc $r['CLNT_01']), TRUE) ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name;")
}

# 3. 导入金博非正式账套中 8 条真实近效期/过期/正常库存批次 (GOODKC -> inventory_batches)
foreach ($r in $dtKc.Rows) {
    $gc = "$($r['GOODCODE'])".Trim()
    $bno = "$($r['GOO2CODE'])".Trim()
    $pdate = EscDate $r['GOO2_01']
    $edate = EscDate $r['GOO2_02']
    if ($edate -eq 'NULL') { $edate = "'2028-12-31'" }
    $qty = EscNum $r['NQUAT'] 10
    $pric = EscNum $r['NPRIC'] 10
    $sbatch = Esc $r['GOO3CODE']
    $whCode = "$($r['CNKUCODE'])".Trim()
    $zType = if ($whCode -eq '002') { 'UNQUALIFIED' } else { 'QUALIFIED' }
    $jbBatchNo = "JB-$bno"
    [void]$sbDemo.AppendLine(@"
INSERT INTO inventory_batches (
    id, warehouse_id, zone_id, product_id, batch_no, sterilization_batch, production_date, expiry_date,
    unit_cost, qty_on_hand, qty_reserved, status, source_doc_type, source_doc_no
)
SELECT
    gen_random_uuid(), wz.warehouse_id, wz.id, p.id, '$jbBatchNo', $sbatch, $pdate, $edate,
    $pric, $qty, 0, 'NORMAL', 'JINBO_IMPORT', 'KingboxQXWCS'
FROM products p
JOIN warehouse_zones wz ON wz.zone_type = '$zType'
WHERE p.code = $(EscReq $gc '')
  AND NOT EXISTS (SELECT 1 FROM inventory_batches b WHERE b.product_id = p.id AND b.batch_no = '$jbBatchNo')
LIMIT 1;
"@)
}

# 4. 导入金博非正式账套的有效采购订单 (JHDD_H + JHDD_B -> purchase_orders)
foreach ($h in $dtJhddH.Rows) {
    $bno = "$($h['BILL_NO'])".Trim()
    $bnono = "$($h['BILLNONO'])".Trim()
    $sc = "$($h['SUPPCODE'])".Trim()
    $od = EscDate $h['XDATE']
    if ($od -eq 'NULL') { $od = 'CURRENT_DATE' }
    $tot = EscNum $h['HE_ALLP'] 0
    $he = "$($h['BILL_HE'])".Trim()
    $st = if ($he -ne '') { 'APPROVED' } else { 'DRAFT' }
    $buyer = EscReq $h['WORKNAME'] '李欢欢'
    [void]$sbDemo.AppendLine(@"
INSERT INTO purchase_orders (id, po_no, supplier_id, order_date, total_amount, status, buyer_id, buyer_name, remark)
SELECT gen_random_uuid(), '$bno', s.id, $od, $tot, '$st', (SELECT id FROM users WHERE employee_no='0016' LIMIT 1), $buyer, COALESCE($(Esc $h['XNOTE']), '从金博非正式账套导入')
FROM suppliers s WHERE s.code = 'JB-S-$sc'
ON CONFLICT (po_no) DO NOTHING;
"@)
    $bRows = $dtJhddB.Select("BILLNONO = '$($bnono -replace "'","''")'")
    foreach ($b in $bRows) {
        $gc = "$($b['GOODCODE'])".Trim()
        $q = EscNum $b['XQUAT'] 1
        if ([decimal]$q -le 0) { $q = '1' }
        $pr = EscNum $b['XPRIC'] 0
        $la = EscNum $b['XALLP'] 0
        $tr = EscNum $b['XTAXR'] 13
        [void]$sbDemo.AppendLine(@"
INSERT INTO purchase_order_items (id, po_id, product_id, qty, received_qty, unit_price, tax_rate, line_amount, remark)
SELECT gen_random_uuid(), po.id, p.id, $q, 0, $pr, $tr, $la, $(Esc $b['XMEMO'])
FROM purchase_orders po, products p
WHERE po.po_no = '$bno' AND p.code = $(EscReq $gc '')
  AND NOT EXISTS (SELECT 1 FROM purchase_order_items i WHERE i.po_id = po.id AND i.product_id = p.id);
"@)
    }
}

[void]$sbDemo.AppendLine("COMMIT;")
$demoSqlFile = Join-Path $tmpDir 'jinbo_demo_biz.sql'
[System.IO.File]::WriteAllText($demoSqlFile, $sbDemo.ToString(), (New-Object System.Text.UTF8Encoding($false)))

Write-Host '[3/5] 正在导入公共配置与基础主数据到【非正式演示账套 huachang_erp_demo】...' -ForegroundColor Cyan
& $psql -v ON_ERROR_STOP=1 -U postgres -h 127.0.0.1 -d huachang_erp_demo -f $commonSqlFile | Out-Null
if ($LASTEXITCODE -ne 0) { throw "导入 demo 公共配置失败！" }

Write-Host '[4/5] 正在导入金博测试往来、8 条效期批次与采购订单到【非正式演示账套 huachang_erp_demo】...' -ForegroundColor Cyan
& $psql -v ON_ERROR_STOP=1 -U postgres -h 127.0.0.1 -d huachang_erp_demo -f $demoSqlFile | Out-Null
if ($LASTEXITCODE -ne 0) { throw "导入 demo 业务数据失败！" }

Write-Host '[5/5] 正在同步人员档案、15条审批流程(30节点)、405种器械、25家厂家、389经营范围、4021税收编码、160会计科目到【正式账套 huachang_erp_prod】（零测试单据污染）...' -ForegroundColor Cyan
& $psql -v ON_ERROR_STOP=1 -U postgres -h 127.0.0.1 -d huachang_erp_prod -f $commonSqlFile | Out-Null
if ($LASTEXITCODE -ne 0) { throw "同步 prod 基础配置失败！" }

Write-Host '=== 导入完成！实时核验双库记录数 ===' -ForegroundColor Green
& $psql -U postgres -h 127.0.0.1 -d huachang_erp_demo -c "
SELECT 'DEMO' AS db,
  (SELECT count(*) FROM users) AS users,
  (SELECT count(*) FROM workflow_definitions) AS wf_defs,
  (SELECT count(*) FROM workflow_nodes) AS wf_nodes,
  (SELECT count(*) FROM manufacturers) AS mfgs,
  (SELECT count(*) FROM products) AS prods,
  (SELECT count(*) FROM suppliers) AS sups,
  (SELECT count(*) FROM customers) AS custs,
  (SELECT count(*) FROM inventory_batches) AS batches,
  (SELECT count(*) FROM purchase_orders) AS pos,
  (SELECT count(*) FROM tax_codes) AS tax_codes,
  (SELECT count(*) FROM fin_accounts) AS fin_accts,
  (SELECT count(*) FROM dict_items di JOIN dicts d ON d.id=di.dict_id WHERE d.code='business_scope') AS jyfw;
"
& $psql -U postgres -h 127.0.0.1 -d huachang_erp_prod -c "
SELECT 'PROD' AS db,
  (SELECT count(*) FROM users) AS users,
  (SELECT count(*) FROM workflow_definitions) AS wf_defs,
  (SELECT count(*) FROM workflow_nodes) AS wf_nodes,
  (SELECT count(*) FROM manufacturers) AS mfgs,
  (SELECT count(*) FROM products) AS prods,
  (SELECT count(*) FROM suppliers) AS sups,
  (SELECT count(*) FROM customers) AS custs,
  (SELECT count(*) FROM inventory_batches) AS batches,
  (SELECT count(*) FROM purchase_orders) AS pos,
  (SELECT count(*) FROM tax_codes) AS tax_codes,
  (SELECT count(*) FROM fin_accounts) AS fin_accts,
  (SELECT count(*) FROM dict_items di JOIN dicts d ON d.id=di.dict_id WHERE d.code='business_scope') AS jyfw;
"
