# -*- mode: python ; coding: utf-8 -*-
"""
PyInstaller 打包配置：把 CodeBuddy2API 后端打包为单个 exe（含 frontend/dist）。
桌面端将此后端 exe 作为托管进程随应用启动。
"""
import os
from pathlib import Path

ROOT = Path(SPECPATH).parent  # 仓库根目录（SPECPATH = spec 文件所在目录 desktop/）

a = Analysis(
    [str(ROOT / 'web.py')],
    pathex=[str(ROOT)],
    binaries=[],
    datas=[
        # 管理台前端构建产物（前端路由依赖 frontend/dist/index.html，缺失会快速失败）
        (str(ROOT / 'frontend' / 'dist'), 'frontend/dist'),
    ],
    hiddenimports=[
        'uvicorn.logging',
        'uvicorn.loops.auto',
        'uvicorn.protocols.http.auto',
        'uvicorn.protocols.websockets.auto',
        'uvicorn.lifespan.on',
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=['tkinter'],
    noarchive=False,
)
pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.datas,
    [],
    name='codebuddy2api-backend',
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,  # 无控制台窗口；日志写入数据目录
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)
