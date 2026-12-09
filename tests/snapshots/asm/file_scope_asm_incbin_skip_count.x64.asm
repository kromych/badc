
file_scope_asm_incbin_skip_count.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rcx # <addr>
               	cmpb	$0x50, (%rcx)
               	je	<addr>
               	incl	%eax
               	retq
               	movl	$0x1, %edx
               	cmpb	$0x41, 0x1(%rcx)
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x2, %edx
               	cmpb	$0x59, 0x2(%rcx)
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x3, %edx
               	cmpb	$0x4c, 0x3(%rcx)
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x4, %edx
               	cmpb	$0x4f, 0x4(%rcx)
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x5, %edx
               	cmpb	$0x41, 0x5(%rcx)
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x6, %edx
               	cmpb	$0x44, 0x6(%rcx)
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	leaq	<rip>, %rdx # <addr>
               	addq	$0x7, %rcx
               	cmpq	%rcx, %rdx
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	subq	%rdx, %rcx
               	cmpq	$0x2, %rcx
               	jne	<addr>
               	cmpb	$0x30, (%rdx)
               	jne	<addr>
               	cmpb	$0x31, 0x1(%rdx)
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	retq
