
inline_asm_frame_region_reuse.x64:	file format elf64-x86-64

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

<main>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	incq	%rcx
               	incq	%rcx
               	incq	%rcx
               	incq	%rcx
               	incq	%rcx
               	incq	%rcx
               	incq	%rcx
               	incq	%rcx
               	movl	$0x1, %edx
               	cmpq	$0x8, %rcx
               	cmovneq	%rdx, %rax
               	retq
