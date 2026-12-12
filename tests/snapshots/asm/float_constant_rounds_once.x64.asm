
float_constant_rounds_once.x64:	file format elf64-x86-64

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
               	movl	$0x3f800001, (%rsp)     # imm = 0x3F800001
               	cmpl	$0x3f800001, (%rsp)     # imm = 0x3F800001
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	shlq	$0x2, %rsi
               	addq	%rcx, %rsi
               	movl	(%rsi), %esi
               	cmpl	(%rdx,%rax,4), %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0xa, %eax
               	jb	<addr>
               	movl	$0x2a, %eax
               	addq	$0x18, %rsp
               	retq
               	addl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
