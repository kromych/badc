
byte_store_wide_merge.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<store_be32>:
               	movl	%esi, %eax
               	bswapl	%eax
               	movl	%eax, (%rdi)
               	retq

<store_le32>:
               	movl	%esi, (%rdi)
               	retq

<store_be64>:
               	movq	%rsi, %rax
               	bswapq	%rax
               	movq	%rax, (%rdi)
               	retq

<store_le16>:
               	movw	%si, (%rdi)
               	retq

<store_be24>:
               	movl	%esi, %eax
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, (%rdi)
               	shrq	$0x8, %rax
               	movb	%al, 0x1(%rdi)
               	movb	%sil, 0x2(%rdi)
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
