cp apply-box-default.sh ../apply-box-default.new.sh
git rm -f apply-box-default.sh
git commit -m "Remove the helper script" -m "It is only used to apply the patches and does not belong in the repository."