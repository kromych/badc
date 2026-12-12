
param_incoming_reg_clobber.x64:	file format elf64-x86-64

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
               	leaq	(%rsp), %rcx
               	movw	$0x201, (%rsp)          # imm = 0x201
               	movw	$0x403, 0x2(%rsp)       # imm = 0x403
               	movw	$0x605, 0x4(%rsp)       # imm = 0x605
               	movl	$0x8, %edx
               	movw	$0x807, 0x6(%rsp)       # imm = 0x807
               	leaq	0x8(%rsp), %rax
               	addq	$0x7, %rax
               	leal	-0x1(%rdx), %esi
               	decq	%rax
               	incq	%rcx
               	movsbq	-0x1(%rcx), %rdx
               	movb	%dl, 0x1(%rax)
               	movq	%rsi, %rdx
               	leal	-0x1(%rdx), %esi
               	testl	%edx, %edx
               	jne	<addr>
               	xorl	%eax, %eax
               	leaq	0x8(%rsp), %rdx
               	cmpb	$0x8, 0x8(%rsp)
               	je	<addr>
               	addl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1, %eax
               	cmpb	$0x7, 0x9(%rsp)
               	jne	<addr>
               	movl	$0x2, %eax
               	cmpb	$0x6, 0xa(%rsp)
               	jne	<addr>
               	movl	$0x3, %eax
               	cmpb	$0x5, 0xb(%rsp)
               	jne	<addr>
               	movl	$0x4, %eax
               	cmpb	$0x4, 0xc(%rsp)
               	jne	<addr>
               	movl	$0x5, %eax
               	cmpb	$0x3, 0xd(%rsp)
               	jne	<addr>
               	movl	$0x6, %eax
               	cmpb	$0x2, 0xe(%rsp)
               	jne	<addr>
               	movl	$0x7, %eax
               	cmpb	$0x1, 0xf(%rsp)
               	jne	<addr>
               	leaq	(%rsp), %rax
               	movl	$0x8, %ecx
               	leal	-0x1(%rcx), %esi
               	incq	%rdx
               	incq	%rax
               	movsbq	-0x1(%rax), %rcx
               	movb	%cl, -0x1(%rdx)
               	movq	%rsi, %rcx
               	leal	-0x1(%rcx), %esi
               	testl	%ecx, %ecx
               	jne	<addr>
               	xorl	%eax, %eax
               	cmpb	$0x1, 0x8(%rsp)
               	je	<addr>
               	addl	$0x14, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1, %ecx
               	cmpb	$0x2, 0x9(%rsp)
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x2, %ecx
               	cmpb	$0x3, 0xa(%rsp)
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x3, %ecx
               	cmpb	$0x4, 0xb(%rsp)
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x4, %ecx
               	cmpb	$0x5, 0xc(%rsp)
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x5, %ecx
               	cmpb	$0x6, 0xd(%rsp)
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x6, %ecx
               	cmpb	$0x7, 0xe(%rsp)
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x7, %ecx
               	cmpb	$0x8, 0xf(%rsp)
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq
