
string_literal_address_constant.x64:	file format elf64-x86-64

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
               	movl	$0x1, %eax
               	movl	%eax, (%rsp)
               	movl	$0x0, 0x8(%rsp)
               	movq	<rip>, %rcx # <addr>
               	cmpb	$0x65, (%rcx)
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpb	$0x6c, (%rcx)
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpb	$0x6c, (%rcx)
               	je	<addr>
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x68, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x6f, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x65, (%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x6c, (%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x62, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x64, 0x1(%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x66, (%rax)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x62, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x63, (%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpw	$0x62, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x62, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$-0x7f, (%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpl	$-0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x61, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x63, <rip> # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x8000, <rip> # imm = 0x8000
                                                # <addr>
               	jne	<addr>
               	cmpl	$-0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x79, (%rax)
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpb	$0x7a, (%rcx)
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpl	$0x79, (%rcx)
               	je	<addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	cmpb	$0x79, (%rcx)
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpb	$0x7a, (%rcx)
               	jne	<addr>
               	movq	<rip>, %rdx # <addr>
               	cmpl	$0x79, (%rdx)
               	je	<addr>
               	xorl	%ecx, %ecx
               	testq	%rax, %rax
               	je	<addr>
               	cmpb	$0x79, (%rax)
               	jne	<addr>
               	cmpb	$0x7a, (%rcx)
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	movslq	(%rsp), %rcx
               	cmpl	$0x62, (%rax,%rcx,4)
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rsp), %eax
               	shll	%eax
               	movslq	%eax, %rax
               	cmpl	$0x7a, (%rcx,%rax,4)
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	movslq	0x8(%rsp), %rcx
               	cmpw	$0x8000, (%rax,%rcx,2)  # imm = 0x8000
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	movslq	0x8(%rsp), %rcx
               	cmpb	$-0x1, (%rax,%rcx)
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
