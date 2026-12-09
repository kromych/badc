
signed_cast_extends.x64:	file format elf64-x86-64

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

<rtu>:
               	subq	$0x18, %rsp
               	movl	%edi, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x18, %rsp
               	movl	$0xff, %edi
               	callq	<addr>
               	andl	$0xff, %eax
               	movsbq	%al, %rax
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x80, %edi
               	callq	<addr>
               	andl	$0xff, %eax
               	movsbq	%al, %rax
               	cmpl	$-0x80, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x7f, %edi
               	callq	<addr>
               	andl	$0xff, %eax
               	movsbq	%al, %rax
               	cmpl	$0x7f, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0xff, %edi
               	callq	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x12345678, %edi       # imm = 0x12345678
               	callq	<addr>
               	movsbq	%al, %rax
               	cmpl	$0x78, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1234abff, %edi       # imm = 0x1234ABFF
               	callq	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0xffff, %edi           # imm = 0xFFFF
               	callq	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movswq	%ax, %rax
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x8000, %edi           # imm = 0x8000
               	callq	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movswq	%ax, %rax
               	cmpl	$0xffff8000, %eax       # imm = 0xFFFF8000
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x12345678, %edi       # imm = 0x12345678
               	callq	<addr>
               	movswq	%ax, %rax
               	cmpl	$0x5678, %eax           # imm = 0x5678
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1234ffff, %edi       # imm = 0x1234FFFF
               	callq	<addr>
               	movswq	%ax, %rax
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0xffffffd6, %edi       # imm = 0xFFFFFFD6
               	callq	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x2a, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0xff, %edi
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0xff, %r10d
               	movq	%r10, 0x8(%rsp)
               	movl	$0x42, %edi
               	callq	<addr>
               	movl	%eax, %r10d
               	andl	$0xff, %r10d
               	movq	%r10, (%rsp)
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	0x8(%rsp), %rax
               	movsbq	%al, %rax
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	(%rsp), %rax
               	orl	$0xffffff00, %eax       # imm = 0xFFFFFF00
               	cmpl	$0xffffff42, %eax       # imm = 0xFFFFFF42
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
