
overaligned_automatic_boundaries.x64:	file format elf64-x86-64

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

<at_page>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	movq	$0x0, (%rsp)
               	andq	$-0x1000, %rsp          # imm = 0xF000
               	movq	$0x0, (%rsp)
               	leaq	(%rsp), %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0x1, %edx
               	movb	%dl, (%rsp)
               	movb	$0x2, 0xfff(%rsp)
               	andl	$0xfff, %ecx            # imm = 0xFFF
               	xorl	%eax, %eax
               	testl	%ecx, %ecx
               	cmovneq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	cmpb	$0x2, 0xfff(%rsp)
               	sete	%al
               	movzbq	%al, %rax
               	leave
               	retq

<over_a_page>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x340, %rsp            # imm = 0x340
               	movq	$0x0, (%rsp)
               	andq	$-0x40, %rsp
               	movq	$0x0, (%rsp)
               	leaq	(%rsp), %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0x1, %edx
               	movb	%dl, (%rsp)
               	movb	$0x2, 0x1000(%rsp)
               	movb	$0x3, 0x2327(%rsp)
               	andl	$0x3f, %ecx
               	xorl	%eax, %eax
               	testl	%ecx, %ecx
               	cmovneq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	cmpb	$0x2, 0x1000(%rsp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpb	$0x3, 0x2327(%rsp)
               	sete	%al
               	movzbq	%al, %rax
               	leave
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x180, %rsp            # imm = 0x180
               	andq	$-0x40, %rsp
               	leaq	(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	movl	$0x1, %ecx
               	movw	%cx, (%rsp)
               	movl	$0x2, %edx
               	movw	%dx, 0x7e(%rsp)
               	testb	$0xf, %al
               	jne	<addr>
               	leaq	0x120(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x7, 0x120(%rsp)
               	movq	$0x8, 0x138(%rsp)
               	testb	$0xf, %al
               	jne	<addr>
               	leaq	(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0xa00000009, %rsi      # imm = 0xA00000009
               	movq	%rsi, (%rsp)
               	testb	$0x1f, %al
               	jne	<addr>
               	leaq	0x140(%rsp), %rax
               	movb	%cl, 0x140(%rsp)
               	leaq	0x100(%rsp), %rcx
               	movb	%dl, 0x100(%rsp)
               	leaq	(%rsp), %rdx
               	movb	$0x3, (%rsp)
               	movq	%rax, <rip> # <addr>
               	testb	$0xf, %al
               	jne	<addr>
               	testb	$0x1f, %cl
               	jne	<addr>
               	testb	$0x3f, %dl
               	jne	<addr>
               	cmpb	$0x1, 0x140(%rsp)
               	jne	<addr>
               	cmpb	$0x2, 0x100(%rsp)
               	jne	<addr>
               	cmpb	$0x3, (%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	leave
               	retq
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x5, %eax
               	leave
               	retq
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x6, %eax
               	leave
               	retq
               	leaq	0x80(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	movw	$0x4, 0x80(%rsp)
               	testb	$0x1f, %al
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %eax
               	leave
               	retq
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	$0x7, %eax
               	leave
               	retq
               	movl	$0x3, %eax
               	leave
               	retq
               	movq	%rdx, %rax
               	leave
               	retq
               	movq	%rcx, %rax
               	leave
               	retq
