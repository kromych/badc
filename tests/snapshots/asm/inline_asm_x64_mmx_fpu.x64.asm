
inline_asm_x64_mmx_fpu.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	movq	$0x0, 0x8(%rsp)
               	movslq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	0x8(%rsp), %rax
               	movq	%mm0, (%rax)
               	leaq	0x8(%rsp), %rax
               	movq	(%rax), %mm1
               	movq	%mm2, %mm3
               	movq	%mm4, %rax
               	movq	%rax, %mm5
               	fninit
               	wait
               	emms
               	movq	0x8(%rsp), %rax
               	addq	$0x18, %rsp
               	retq
