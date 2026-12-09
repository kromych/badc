
declared_object_copied_whole.x64:	file format elf64-x86-64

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

<chain>:
               	andl	$0x1, %edi
               	movb	%dil, <rip> # <addr>
               	movb	%dil, <rip> # <addr>
               	retq

<to_global>:
               	leaq	<rip>, %rax # <addr>
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm14, 0x40(%rax)
               	movq	$0x0, 0x50(%rax)
               	movl	%edi, <rip> # <addr>
               	leal	0x1(%rdi), %eax
               	movl	%eax, <rip> # <addr>
               	leal	0x2(%rdi), %eax
               	movl	%eax, <rip> # <addr>
               	leal	0x3(%rdi), %eax
               	movl	%eax, <rip> # <addr>
               	retq

<to_local>:
               	leal	0x1(%rdi), %eax
               	imull	$0x64, %edi, %ecx
               	addl	%ecx, %eax
               	retq

<through_member>:
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movups	%xmm14, 0x10(%rdi)
               	movups	%xmm14, 0x20(%rdi)
               	movups	%xmm14, 0x30(%rdi)
               	movups	%xmm14, 0x40(%rdi)
               	movq	$0x0, 0x50(%rdi)
               	movl	%esi, 0x54(%rdi)
               	leal	0x1(%rsi), %eax
               	movl	%eax, 0x44(%rdi)
               	retq

<main>:
               	subq	$0x68, %rsp
               	movzbq	<rip>, %rax # <addr>
               	andl	$-0x2, %eax
               	movb	%al, <rip> # <addr>
               	movzbq	<rip>, %rax # <addr>
               	andl	$-0x2, %eax
               	movb	%al, <rip> # <addr>
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	movzbq	<rip>, %rax # <addr>
               	andl	$0x1, %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movzbq	<rip>, %rax # <addr>
               	andl	$0x1, %eax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	$0x63, <rip> # <addr>
               	movl	$0x63, <rip> # <addr>
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x5, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x6, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x7, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x8, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	cmpl	$0x195, %eax            # imm = 0x195
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	$0x63, 0x18(%rsp)
               	movl	$0x63, 0x5c(%rsp)
               	movl	<rip>, %esi # <addr>
               	leaq	0x8(%rsp), %rdi
               	callq	<addr>
               	cmpq	$0x0, 0x18(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	0x5c(%rsp), %eax
               	cmpl	$0x7, %eax
               	jne	<addr>
               	movl	0x4c(%rsp), %eax
               	cmpl	$0x8, %eax
               	jne	<addr>
               	cmpl	$0x0, 0x38(%rsp)
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x68, %rsp
               	retq
