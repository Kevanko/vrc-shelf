"""VRC Shelf Linux desktop, with native Qt tray, filesystem links and background indexing."""
import os
import sys
import time
import json
import subprocess
import shutil
import hashlib
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0,str(Path(__file__).resolve().parent))
from PyQt6.QtWidgets import (QApplication,QMainWindow,QPushButton,QLabel,QLineEdit,QComboBox,
    QFileDialog,QMessageBox,QSystemTrayIcon,QMenu,QTableWidget,QTableWidgetItem,QHeaderView,
    QVBoxLayout,QHBoxLayout,QWidget,QAbstractItemView,QInputDialog)
from PyQt6.QtCore import QTimer,Qt,QSize
from PyQt6.QtGui import QIcon
import setup_library

ICON="/usr/share/icons/hicolor/256x256/apps/vrc-shelf.png"
CONFIG=setup_library.CONFIG/"linux-root.txt"


def index():
    import library,products,media,layout,sources,installation_index
    projects=[]
    for base in [media.ROOT,*sources.active()]:
        for parent,dirs,_ in os.walk(base):
            here=Path(parent)
            dirs[:]=[d for d in dirs if not d.startswith(".") and d not in ("Temp","Library","Logs","node_modules") and not (here/d).is_symlink() and not (here==layout.MANAGED and d in ("Backups","Import","Trash"))]
            if (here/"ProjectSettings/ProjectVersion.txt").is_file() and (here/"Assets").is_dir():
                dirs.clear()
                total=0
                for folder in ("Assets","Packages","ProjectSettings"):
                    for path,children,files in os.walk(here/folder):
                        children[:]=[d for d in children if not (Path(path)/d).is_symlink()]
                        for name in files:
                            f=Path(path)/name
                            if not f.is_symlink() and f.is_file():total+=f.stat().st_size
                projects.append(dict(path=str(here),name=here.name,bytes=total))
    target=media.HOME/"index.json"
    target.write_text(json.dumps({"info":{"projects":projects,"when":int(time.time())}})[:-1]+',"items":[\n]}',encoding="utf8")
    library.incremental()
    products.refresh()
    installation_index.CACHE.mkdir(parents=True,exist_ok=True)
    installation_index.run()
    status=media.load(installation_index.CACHE/"status.json")
    rows=[("Проекты",p["name"],p["bytes"],p["path"],"","") for p in projects]
    for name,row in media.load(media.HOME/"catalog.json").items():
        result=status.get("packages",{}).get(row["sha"])
        count=sum(1 for found,missing,ambiguous in result[1].values() if not missing and not ambiguous) if result else 0
        note="Ошибка" if row.get("broken") or row["sha"] in status["errors"] else (f"В проектах · {count}" if count else "")
        rows.append(("Ассеты",row.get("title") or Path(name).name,row["size"],name,str(media.pic(row.get("pic",""))),note))
    flag=media.HOME/"welcome"
    if flag.exists():
        layout.run("layout")
        layout.run("links")
        flag.unlink()
    else:layout.run("external")
    return rows


def readable(n):
    return f"{n/2**30:.2f} ГиБ" if n>=2**30 else f"{n/2**20:.1f} МиБ"


class Shelf(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("VRC Shelf")
        self.setWindowIcon(QIcon(ICON))
        self.resize(1060,670)
        self.pool=ThreadPoolExecutor(1)
        self.pending=None
        self.rows=[]
        self.setAcceptDrops(True)
        box=QWidget()
        self.setCentralWidget(box)
        body=QVBoxLayout(box)
        line=QHBoxLayout()
        body.addLayout(line)
        line.addWidget(QLabel("<h2>VRC Shelf</h2>"))
        self.mode=QComboBox()
        self.mode.addItems(["Всё","Проекты","Ассеты"])
        self.mode.currentIndexChanged.connect(self.render)
        line.addWidget(self.mode)
        self.search=QLineEdit()
        self.search.setPlaceholderText("Название или путь…")
        self.search.textChanged.connect(self.render)
        line.addWidget(self.search,1)
        line.addWidget(QPushButton("Обновить",clicked=lambda:self.start(index)))
        self.table=QTableWidget(0,4)
        self.table.setHorizontalHeaderLabels(["Название","Тип","Размер","Установка"])
        self.table.horizontalHeader().setSectionResizeMode(0,QHeaderView.ResizeMode.Stretch)
        self.table.setColumnWidth(3,180)
        self.table.setIconSize(QSize(58,48))
        self.table.setSelectionBehavior(QAbstractItemView.SelectionBehavior.SelectRows)
        self.table.setEditTriggers(QAbstractItemView.EditTrigger.NoEditTriggers)
        self.table.verticalHeader().hide()
        self.table.cellDoubleClicked.connect(self.open_folder)
        body.addWidget(self.table)
        self.status=QLabel()
        body.addWidget(self.status)
        tools=QHBoxLayout()
        body.addLayout(tools)
        for label,action in [("Добавить ассет",self.pick),("Папки",self.settings),("Создать ярлыки",self.links),("Бекап проекта",self.backup),("Открыть папку",self.open_folder)]:
            tools.addWidget(QPushButton(label,clicked=action))
        self.tray=QSystemTrayIcon(QIcon(ICON),self)
        menu=QMenu(self)
        menu.addAction("Открыть",self.reveal)
        menu.addAction("Выход",QApplication.quit)
        self.tray.setContextMenu(menu)
        self.tray.activated.connect(lambda reason:self.reveal() if reason==QSystemTrayIcon.ActivationReason.Trigger else None)
        self.tray.show()
        self.timer=QTimer(self)
        self.timer.timeout.connect(self.poll)
        self.timer.start(250)
        self.start(index)

    def reveal(self):
        self.showNormal()
        self.raise_()
        self.activateWindow()

    def closeEvent(self,event):
        if self.tray.isSystemTrayAvailable():
            self.hide()
            event.ignore()
        else:event.accept()

    def start(self,action):
        if self.pending:
            self.status.setText("Дождись завершения текущей операции")
            return
        self.status.setText("Проверяю библиотеку…")
        self.pending=self.pool.submit(action)

    def poll(self):
        if not self.pending or not self.pending.done():return
        future,self.pending=self.pending,None
        try:
            result=future.result()
            if isinstance(result,tuple):
                self.rows,log=result
                self.render()
                self.status.setText(" · ".join(log)[:180])
            elif isinstance(result,list):
                self.rows=result
                self.render()
            else:
                self.status.setText(str(result))
                if not self.isVisible():self.tray.showMessage("VRC Shelf",str(result))
        except Exception as error:self.status.setText(str(error))

    def render(self,*args):
        import media
        selected=[r for r in self.rows if (not self.mode.currentIndex() or self.mode.currentText()==r[0]) and self.search.text().casefold() in (r[1]+r[3]).casefold()]
        self.table.setSortingEnabled(False)
        self.table.setRowCount(len(selected))
        for i,(kind,label,n,path,icon,note) in enumerate(selected):
            for j,text in enumerate((label,kind,readable(n),note)):
                value=QTableWidgetItem(text)
                value.setToolTip(path)
                if j==0 and icon and Path(icon).is_file():value.setIcon(QIcon(icon))
                self.table.setItem(i,j,value)
            self.table.setRowHeight(i,54)
        self.table.setSortingEnabled(True)
        import drives
        self.status.setText(f"{len(selected)} из {len(self.rows)}   ·   "+"   ·   ".join(f"{r['name']}  {readable(r['assets']+r['projects'])}   Свободно {readable(r['free'])}" for r in drives.stats()))

    def selected(self):
        item=self.table.item(self.table.currentRow(),0)
        return Path(item.toolTip()) if item else None

    def open_folder(self,*args):
        p=self.selected()
        if p:subprocess.Popen(["xdg-open",str(p if p.is_dir() else p.parent)])

    def links(self):
        import layout
        def job():
            layout.run("layout")
            return "Создано ярлыков · "+str(layout.run("links")["links"])
        self.start(job)

    def settings(self):
        import sources
        if self.pending:return
        options=["+ Подключить папку","Сменить основную при следующем запуске"]+["Отключить "+str(p) for p in sources.roots()]
        choice,ok=QInputDialog.getItem(self,"Библиотека","Папки",options,0,False)
        if not ok:return
        try:
            if choice==options[0]:
                folder=QFileDialog.getExistingDirectory(self,"Дополнительная папка")
                if not folder:return
                sources.add(Path(folder))
            elif choice==options[1]:
                new=QFileDialog.getExistingDirectory(self,"Основная папка")
                if new:
                    setup_library.prepare(new)
                    CONFIG.write_text(new,encoding="utf8")
                    self.status.setText("Изменения вступят в силу после перезапуска")
                return
            else:sources.detach(sources.identifier(Path(choice.removeprefix("Отключить "))))
            self.start(index)
        except Exception as error:self.status.setText(str(error))

    def backup(self):
        import snapshot,layout
        p=self.selected()
        if not p or not (p/"ProjectSettings/ProjectVersion.txt").is_file():
            self.status.setText("Выбери проект")
            return
        folder=layout.MANAGED/"Backups"/(p.name+"-"+hashlib.sha256(str(p).encode()).hexdigest()[:8])
        out=folder/f"backup-{int(time.time())}.zip"
        def job():
            snapshot.capture(p,out,1,False)
            return "Бекап сохранён · "+str(out)
        self.start(job)

    def dragEnterEvent(self,event):
        if event.mimeData().hasUrls():event.acceptProposedAction()

    def dropEvent(self,event):
        self.receive([Path(u.toLocalFile()) for u in event.mimeData().urls() if u.isLocalFile()])

    def pick(self):
        names,_=QFileDialog.getOpenFileNames(self,"Пакеты и архивы")
        if names:self.receive(list(map(Path,names)))

    def receive(self,paths):
        import inbox
        def job():
            results=inbox.receive_many(paths)
            return index(),results
        if self.pending:return
        self.start(job)



def main():
    app=QApplication(sys.argv)
    app.setStyleSheet("QWidget{background:#11141c;color:#edf0fa;font-size:14px}QTableWidget{gridline-color:#272c39;selection-background-color:#393358}QHeaderView::section,QPushButton,QComboBox,QLineEdit{background:#232838;padding:10px;border:none;border-radius:6px}QPushButton:hover{background:#56458a}")
    path=CONFIG.read_text("utf8") if CONFIG.exists() else ""
    first=not path
    if not Path(path).is_dir() or not path:
        path=QFileDialog.getExistingDirectory(None,"Основная библиотека VRC Shelf")
    if not path:return
    root,home=setup_library.prepare(path)
    CONFIG.write_text(path,"utf8")
    os.environ.update(SHELF_HOME=str(home),SHELF_ROOT=str(root),SHELF_7Z=shutil.which("7zz") or "7z")
    if first:
        import sources
        while QMessageBox.question(None,"Папки","Подключить ещё папку? Оригиналы останутся на месте.",QMessageBox.StandardButton.Yes|QMessageBox.StandardButton.No,QMessageBox.StandardButton.No)==QMessageBox.StandardButton.Yes:
            extra=QFileDialog.getExistingDirectory(None,"Дополнительные проекты и ассеты")
            if not extra:break
            try:sources.add(Path(extra))
            except ValueError as exc:QMessageBox.warning(None,"Папки",str(exc))
        (home/"welcome").touch()
    win=Shelf()
    win.show()
    sys.exit(app.exec())


if __name__=="__main__":
    main()
