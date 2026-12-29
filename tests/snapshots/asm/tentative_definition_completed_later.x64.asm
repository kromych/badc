
tentative_definition_completed_later.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rdx # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %r8 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	$0x1, <rip> # <addr>
               	movl	$0x2, %ecx
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3, %eax
               	movq	%rax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	cmpq	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x3, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	movabsq	$0x1122334455667788, %r11 # imm = 0x1122334455667788
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	%rcx, %rax
               	retq
               	cmpq	%rdx, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	addq	$0x10, %rdx
               	cmpq	%rdx, %rsi
               	je	<addr>
               	retq
               	movl	$0x4, %edx
               	movq	%rdx, <rip> # <addr>
               	movl	$0x5, %esi
               	movq	%rsi, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	%rdi, <rip> # <addr>
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	cmpq	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x6, <rip> # <addr>
               	je	<addr>
               	movq	%rdx, %rax
               	retq
               	movl	$0x7, %edx
               	movb	%dl, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	cmpb	$0x7, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %esi
               	movq	%rsi, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	cmpq	$0x8, <rip> # <addr>
               	je	<addr>
               	movq	%rdi, %rax
               	retq
               	movl	$0x9, %edi
               	movq	%rdi, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movq	%rdx, %rax
               	retq
               	movq	$0xa, <rip> # <addr>
               	movl	$0xb, %edx
               	movb	%dl, <rip> # <addr>
               	movb	%dl, <rip> # <addr>
               	testb	$0x1f, %r8b
               	jne	<addr>
               	cmpq	$0xa, <rip> # <addr>
               	je	<addr>
               	movq	%rsi, %rax
               	retq
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	movq	%rsi, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	movq	<rip>, %rsi # <addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	%rdi, %rax
               	retq
               	movq	$-0x1, <rip> # <addr>
               	movb	%cl, <rip> # <addr>
               	movb	$0xc, <rip> # <addr>
               	cmpb	$0x2, <rip> # <addr>
               	jne	<addr>
               	movl	$0xd, %ecx
               	movq	%rcx, <rip> # <addr>
               	cmpq	$0x8, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movq	%rcx, %rax
               	retq
               	retq
               	movq	%rdx, %rax
               	retq
               	movq	%rsi, %rax
               	retq
