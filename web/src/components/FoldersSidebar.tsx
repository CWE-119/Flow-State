import { useMemo, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  Check,
  ChevronRight,
  Edit2,
  Folder as FolderIcon,
  FolderOpen,
  FolderPlus,
  GripVertical,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { toast } from "sonner";
import { useNotes } from "@/contexts/NotesContext";
import { getFolderId, getNoteFolderId } from "@/lib/note-links";
import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";

const folderColors = [
  "#F7374F",
  "#BE3144",
  "#921A40",
  "#872341",
  "#88304E",
  "#522546",
  "#C75B7A",
  "#E17564",
  "#F4D9D0",
  "#DDC3C3",
  "#D9ABAB",
  "#C8AAAA",
  "#9F8383",
  "#A376A2",
  "#8D5F8C",
  "#6B3F69",
  "#574964",
  "#94B4C1",
  "#547792",
  "#435663",
  "#3B4953",
  "#313647",
  "#213448",
  "#09122C",
  "#5227FF",
  "#EBF4DD",
  "#A3B087",
  "#9EBC8A",
  "#90AB8B",
  "#73946B",
  "#5A7863",
  "#537D5D",
  "#FFF8D4",
  "#FFDAB3",
  "#EAE0CF",
  "#D2D0A0",
  "#2C2C2C",
];

interface TreeNode {
  id: string;
  name: string;
  color?: string | null;
  children: TreeNode[];
}

const NOTE_DND_TYPE = "application/x-focus-note";
const FOLDER_DND_TYPE = "application/x-focus-folder";

const FoldersSidebar = () => {
  const {
    folders,
    allNotes,
    selectedFolderId,
    selectFolder,
    createFolder,
    renameFolder,
    reorderFolders,
    deleteFolder,
    moveNoteToFolder,
  } = useNotes();

  const [isCreating, setIsCreating] = useState(false);
  const [newFolderName, setNewFolderName] = useState("");
  const [selectedColor, setSelectedColor] = useState(folderColors[0]);
  const [parentForNew, setParentForNew] = useState<string | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingName, setEditingName] = useState("");
  const [editingError, setEditingError] = useState<string | null>(null);
  const [deleteConfirmId, setDeleteConfirmId] = useState<string | null>(null);
  const [folderQuery, setFolderQuery] = useState("");
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [noteDropTargetId, setNoteDropTargetId] = useState<string | null>(null);
  const [folderDragId, setFolderDragId] = useState<string | null>(null);
  const [folderDropTargetId, setFolderDropTargetId] = useState<string | null>(null);

  const noteCountsByFolder = useMemo(() => {
    const counts = new Map<string, number>();
    allNotes.forEach((note) => {
      const folderId = getNoteFolderId(note);
      if (folderId) counts.set(folderId, (counts.get(folderId) || 0) + 1);
    });
    return counts;
  }, [allNotes]);

  const topLevelIds = useMemo(
    () =>
      folders
        .filter((folder) => folder.parentId == null || String(folder.parentId) === "")
        .map((folder) => getFolderId(folder)),
    [folders]
  );

  const tree = useMemo<TreeNode[]>(() => {
    const query = folderQuery.trim().toLowerCase();
    const nodes = new Map<string, TreeNode>();

    folders.forEach((folder) => {
      const id = getFolderId(folder);
      nodes.set(id, {
        id,
        name: folder.name,
        color: folder.color,
        children: [],
      });
    });

    const roots: TreeNode[] = [];
    folders.forEach((folder) => {
      const id = getFolderId(folder);
      const node = nodes.get(id);
      if (!node) return;
      const parentId = folder.parentId == null ? "" : String(folder.parentId);
      const parent = parentId ? nodes.get(parentId) : undefined;
      if (parent && parent.id !== id) parent.children.push(node);
      else roots.push(node);
    });

    if (!query) return roots;

    const filterTree = (items: TreeNode[]): TreeNode[] =>
      items
        .map((node) => {
          const children = filterTree(node.children);
          const matches = node.name.toLowerCase().includes(query);
          if (matches || children.length) return { ...node, children };
          return null;
        })
        .filter(Boolean) as TreeNode[];

    return filterTree(roots);
  }, [folders, folderQuery]);

  const totalSubtreeCount = (node: TreeNode): number =>
    (noteCountsByFolder.get(node.id) || 0) +
    node.children.reduce((total, child) => total + totalSubtreeCount(child), 0);

  const resetCreateForm = () => {
    setNewFolderName("");
    setParentForNew(null);
    setIsCreating(false);
  };

  const handleCreateFolder = async () => {
    const name = newFolderName.trim();
    if (!name) return;

    const folder = await createFolder(name, selectedColor, parentForNew);
    if (folder) {
      if (parentForNew) setCollapsed((previous) => ({ ...previous, [parentForNew]: false }));
      selectFolder(getFolderId(folder));
      resetCreateForm();
    }
  };

  const handleUpdateFolder = async (id: string) => {
    const result = await renameFolder(id, editingName);
    if (!result.ok) {
      const message = result.error || "Could not rename folder";
      setEditingError(message);
      toast.error(message);
      return;
    }

    setEditingId(null);
    setEditingName("");
    setEditingError(null);
    toast.success("Folder renamed");
  };

  const startEditing = (id: string, name: string) => {
    setEditingId(id);
    setEditingName(name);
    setEditingError(null);
  };

  const handleDeleteFolder = async (id: string) => {
    await deleteFolder(id);
    setDeleteConfirmId(null);
  };

  const handleNoteDrop = async (folderId: string, noteId: string) => {
    const moved = await moveNoteToFolder(noteId, folderId);
    if (moved) toast.success("Note moved");
    else toast.error("Could not move note");
  };

  const handleFolderReorderDrop = async (targetId: string) => {
    if (!folderDragId || folderDragId === targetId) return;

    const orderedIds = topLevelIds.filter((id) => id !== folderDragId);
    const targetIndex = orderedIds.indexOf(targetId);
    if (targetIndex < 0) return;

    orderedIds.splice(targetIndex, 0, folderDragId);
    await reorderFolders(orderedIds);
  };

  const renderNode = (node: TreeNode, depth: number) => {
    const isSelected = selectedFolderId === node.id;
    const hasChildren = node.children.length > 0;
    const isOpen = hasChildren && !collapsed[node.id];
    const count = totalSubtreeCount(node);
    const isNoteTarget = noteDropTargetId === node.id;
    const isFolderTarget = folderDropTargetId === node.id;

    return (
      <div key={node.id}>
        <motion.div
          layout
          initial={{ opacity: 0, y: 2 }}
          animate={{ opacity: 1, y: 0 }}
          draggable={depth === 0 && editingId !== node.id}
          onDragStart={(event) => {
            if (depth !== 0) return;
            const dataTransfer = (event as unknown as { dataTransfer?: DataTransfer }).dataTransfer;
            if (!dataTransfer) return;
            dataTransfer.setData(FOLDER_DND_TYPE, node.id);
            dataTransfer.effectAllowed = "move";
            setFolderDragId(node.id);
          }}
          onDragEnd={() => {
            setFolderDragId(null);
            setFolderDropTargetId(null);
            setNoteDropTargetId(null);
          }}
          onDragOver={(event) => {
            const types = Array.from(event.dataTransfer.types || []);
            if (types.includes(NOTE_DND_TYPE)) {
              event.preventDefault();
              event.dataTransfer.dropEffect = "move";
              setNoteDropTargetId(node.id);
              setFolderDropTargetId(null);
            } else if (types.includes(FOLDER_DND_TYPE) && depth === 0 && folderDragId !== node.id) {
              event.preventDefault();
              event.dataTransfer.dropEffect = "move";
              setFolderDropTargetId(node.id);
              setNoteDropTargetId(null);
            }
          }}
          onDragLeave={() => {
            setNoteDropTargetId((previous) => (previous === node.id ? null : previous));
            setFolderDropTargetId((previous) => (previous === node.id ? null : previous));
          }}
          onDrop={(event) => {
            event.preventDefault();
            const noteId = event.dataTransfer.getData(NOTE_DND_TYPE);
            const folderId = event.dataTransfer.getData(FOLDER_DND_TYPE);
            setNoteDropTargetId(null);
            setFolderDropTargetId(null);
            if (noteId) void handleNoteDrop(node.id, noteId);
            else if (folderId && depth === 0) void handleFolderReorderDrop(node.id);
            setFolderDragId(null);
          }}
          className={cn(
            "group flex cursor-pointer items-center gap-1 rounded-md border border-transparent py-1 pr-1 transition-colors",
            isSelected ? "border-primary/30 bg-primary/10" : "hover:bg-muted/60",
            isNoteTarget && "border-primary bg-primary/15 ring-1 ring-primary/40",
            isFolderTarget && "border-dashed border-primary/60",
            folderDragId === node.id && "opacity-50"
          )}
          style={{ paddingLeft: 4 + depth * 14 }}
          onClick={() => selectFolder(node.id)}
        >
          {depth === 0 && (
            <GripVertical className="h-3 w-3 flex-shrink-0 cursor-grab text-muted-foreground/40 opacity-0 group-hover:opacity-100" />
          )}

          <button
            className={cn(
              "flex h-4 w-4 flex-shrink-0 items-center justify-center text-muted-foreground transition-transform",
              !hasChildren && "pointer-events-none opacity-0",
              isOpen && "rotate-90"
            )}
            onClick={(event) => {
              event.stopPropagation();
              setCollapsed((previous) => ({ ...previous, [node.id]: !collapsed[node.id] }));
            }}
            aria-label={isOpen ? "Collapse folder" : "Expand folder"}
          >
            <ChevronRight className="h-3.5 w-3.5" />
          </button>

          {isSelected || isOpen ? (
            <FolderOpen className="h-3.5 w-3.5 flex-shrink-0" style={{ color: node.color || undefined }} />
          ) : (
            <FolderIcon className="h-3.5 w-3.5 flex-shrink-0" style={{ color: node.color || undefined }} />
          )}

          {editingId === node.id ? (
            <div className="flex-1" onClick={(event) => event.stopPropagation()}>
              <div className="flex items-center gap-1">
                <Input
                  value={editingName}
                  onChange={(event) => {
                    setEditingName(event.target.value);
                    setEditingError(null);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") void handleUpdateFolder(node.id);
                    if (event.key === "Escape") {
                      setEditingId(null);
                      setEditingError(null);
                    }
                  }}
                  className={cn("h-6 flex-1 text-xs", editingError && "border-destructive")}
                  autoFocus
                />
                <Button variant="ghost" size="icon" className="h-6 w-6" onClick={() => void handleUpdateFolder(node.id)}>
                  <Check className="h-3 w-3" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  className="h-6 w-6"
                  onClick={() => {
                    setEditingId(null);
                    setEditingError(null);
                  }}
                >
                  <X className="h-3 w-3" />
                </Button>
              </div>
              {editingError && <p className="mt-1 text-[10px] text-destructive">{editingError}</p>}
            </div>
          ) : (
            <>
              <span className="flex-1 truncate text-xs font-body">{node.name}</span>
              <span className="text-[10px] tabular-nums text-muted-foreground group-hover:hidden">
                {count || ""}
              </span>
              <div className="hidden items-center gap-0.5 group-hover:flex">
                <Button
                  variant="ghost"
                  size="icon"
                  className="h-5 w-5"
                  title="New subfolder"
                  onClick={(event) => {
                    event.stopPropagation();
                    setParentForNew(node.id);
                    setIsCreating(true);
                  }}
                >
                  <FolderPlus className="h-3 w-3" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  className="h-5 w-5"
                  title="Rename"
                  onClick={(event) => {
                    event.stopPropagation();
                    startEditing(node.id, node.name);
                  }}
                >
                  <Edit2 className="h-3 w-3" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  className="h-5 w-5 text-destructive hover:text-destructive"
                  title="Delete"
                  onClick={(event) => {
                    event.stopPropagation();
                    setDeleteConfirmId(node.id);
                  }}
                >
                  <Trash2 className="h-3 w-3" />
                </Button>
              </div>
            </>
          )}
        </motion.div>

        <AnimatePresence initial={false}>
          {isOpen && (
            <motion.div
              key={`${node.id}-children`}
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: "auto", opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              transition={{ duration: 0.15 }}
              className="overflow-hidden"
            >
              <div className="space-y-0.5">
                {node.children.map((child) => renderNode(child, depth + 1))}
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    );
  };

  const parentName = parentForNew
    ? folders.find((folder) => getFolderId(folder) === parentForNew)?.name
    : null;

  return (
    <div className="flex h-full flex-col">
      <div className="mb-3 flex items-center justify-between">
        <div>
          <h3 className="font-display text-lg font-semibold">Folders</h3>
          <p className="text-[11px] text-muted-foreground">
            {folders.length} {folders.length === 1 ? "folder" : "folders"}
          </p>
        </div>
        <Button
          variant="ghost"
          size="icon"
          onClick={() => {
            setParentForNew(null);
            setIsCreating(true);
          }}
          title="New Folder"
        >
          <Plus className="h-4 w-4" />
        </Button>
      </div>

      <div className="relative mb-2">
        <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
        <Input
          value={folderQuery}
          onChange={(event) => setFolderQuery(event.target.value)}
          placeholder="Filter folders..."
          className="h-8 pl-8 text-xs"
        />
      </div>

      <div className="sidebar-scroll flex-1 space-y-0.5 overflow-y-auto overscroll-contain pt-1 pr-1">
        {tree.length === 0 ? (
          <p className="py-6 text-center text-xs text-muted-foreground">
            {folderQuery ? "No matching folders" : "No folders yet"}
          </p>
        ) : (
          tree.map((node) => renderNode(node, 0))
        )}
      </div>

      <Dialog
        open={isCreating}
        onOpenChange={(open) => {
          setIsCreating(open);
          if (!open) resetCreateForm();
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {parentName ? `New subfolder in "${parentName}"` : "Create New Folder"}
            </DialogTitle>
          </DialogHeader>
          <div className="space-y-4 py-4">
            <Input
              placeholder="Folder name"
              value={newFolderName}
              onChange={(event) => setNewFolderName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") void handleCreateFolder();
              }}
              autoFocus
            />
            <div className="flex flex-wrap gap-2">
              {folderColors.map((color) => (
                <button
                  key={color}
                  className={cn(
                    "h-8 w-8 rounded-full transition-all",
                    selectedColor === color && "ring-2 ring-primary ring-offset-2"
                  )}
                  style={{ backgroundColor: color }}
                  onClick={() => setSelectedColor(color)}
                  aria-label={`Use folder color ${color}`}
                />
              ))}
            </div>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={resetCreateForm}>
              Cancel
            </Button>
            <Button onClick={() => void handleCreateFolder()}>Create</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={!!deleteConfirmId} onOpenChange={() => setDeleteConfirmId(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Delete Folder?</DialogTitle>
          </DialogHeader>
          <p className="text-muted-foreground">
            This will delete the folder, all of its subfolders and their notes. This action cannot be undone.
          </p>
          <DialogFooter>
            <Button variant="outline" onClick={() => setDeleteConfirmId(null)}>
              Cancel
            </Button>
            <Button
              variant="destructive"
              onClick={() => deleteConfirmId && void handleDeleteFolder(deleteConfirmId)}
            >
              Delete
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
};

export default FoldersSidebar;
