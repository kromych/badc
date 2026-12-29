
int128_cmp.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rax # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rdx # <addr>
               	orq	%rcx, %rdx
               	movq	<rip>, %r8 # <addr>
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdi # <addr>
               	addq	%rdi, %rsi
               	orq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	setne	%dil
               	movzbq	%dil, %rdi
               	movq	%rsi, %r10
               	negq	%r10
               	movq	%r10, 0x8(%rsp)
               	movq	%rdi, %r9
               	negq	%r9
               	movq	<rip>, %rdi # <addr>
               	shlq	$0x3f, %rdi
               	movq	<rip>, %r10 # <addr>
               	movq	%r10, (%rsp)
               	movq	%rdx, %rsi
               	xorq	%rcx, %rsi
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	orq	%r10, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	shlq	$0x3f, %rsi
               	xorq	%rax, %rsi
               	xorq	%rax, %rsi
               	testq	%rsi, %rsi
               	jne	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpq	%r8, %rax
               	setb	%r11b
               	movzbq	%r11b, %r11
               	cmpq	%r8, %rax
               	sete	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rcx, %rdx
               	setb	%r10b
               	movzbq	%r10b, %r10
               	andl	%esi, %r10d
               	orl	%r10d, %r11d
               	testl	%r11d, %r11d
               	je	<addr>
               	cmpq	%rax, %r8
               	setb	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %esi
               	orl	%esi, %r8d
               	testl	%r8d, %r8d
               	jne	<addr>
               	cmpq	%r9, %rax
               	setb	%sil
               	movzbq	%sil, %rsi
               	cmpq	%r9, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpq	0x8(%rsp), %rdx
               	setb	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %ecx
               	orl	%ecx, %esi
               	testl	%esi, %esi
               	je	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rax, %rcx
               	setb	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rax, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testq	%rdx, %rdx
               	setne	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %ecx
               	orl	%ecx, %esi
               	testl	%esi, %esi
               	jne	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jne	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	testl	%r9d, %r9d
               	setl	%r11b
               	movzbq	%r11b, %r11
               	testl	%r9d, %r9d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	movq	0x8(%rsp), %rcx
               	movq	(%rsp), %rsi
               	cmpq	%rsi, %rcx
               	setb	%r10b
               	movzbq	%r10b, %r10
               	andl	%r8d, %r10d
               	orl	%r10d, %r11d
               	testl	%r11d, %r11d
               	je	<addr>
               	cmpq	%rcx, %rsi
               	setb	%r10b
               	movzbq	%r10b, %r10
               	andl	%r10d, %r8d
               	testl	%r8d, %r8d
               	jne	<addr>
               	cmpq	%r9, %rdi
               	setl	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r9, %rdi
               	sete	%r8b
               	movzbq	%r8b, %r8
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %r8d
               	orl	%r8d, %r10d
               	testl	%r10d, %r10d
               	je	<addr>
               	testq	%rdi, %rdi
               	setl	%r8b
               	movzbq	%r8b, %r8
               	testq	%rdi, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	testq	%rsi, %rsi
               	setne	%sil
               	movzbq	%sil, %rsi
               	andl	%esi, %ecx
               	orl	%ecx, %r8d
               	testl	%r8d, %r8d
               	jne	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpq	%rdi, %r9
               	setl	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0x1, %ecx
               	je	<addr>
               	testl	%r9d, %r9d
               	je	<addr>
               	testq	%rdi, %rdi
               	jne	<addr>
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rsi # <addr>
               	cmpq	%rsi, %rcx
               	setl	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %rcx
               	sete	%dil
               	movzbq	%dil, %rdi
               	orl	%edi, %r8d
               	testl	%r8d, %r8d
               	je	<addr>
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	orl	%edi, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0xb, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	testq	%rax, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rsi, %rdx
               	setb	%sil
               	movzbq	%sil, %rsi
               	andq	%rcx, %rsi
               	testq	%rsi, %rsi
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	cmpq	%rdx, %rsi
               	setb	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %ecx
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rcx # <addr>
               	xorq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
