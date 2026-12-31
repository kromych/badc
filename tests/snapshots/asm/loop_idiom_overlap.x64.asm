
loop_idiom_overlap.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	leaq	<rip>, %rdx
               	movzwq	(%rdx), %r10
               	movw	%r10w, (%rcx)
               	movzbq	0x2(%rdx), %r10
               	movb	%r10b, 0x2(%rcx)
               	movsbq	<rip>, %rcx # <addr>
               	movb	%cl, <rip> # <addr>
               	movsbq	<rip>, %rdx # <addr>
               	movb	%dl, <rip> # <addr>
               	movsbq	<rip>, %rsi # <addr>
               	movb	%sil, <rip> # <addr>
               	movb	%cl, <rip> # <addr>
               	movb	%dl, <rip> # <addr>
               	movb	%sil, <rip> # <addr>
               	movb	%cl, <rip> # <addr>
               	movb	%dl, <rip> # <addr>
               	movb	%sil, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x6261636261636261, %rdx # imm = 0x6261636261636261
               	xorq	%rcx, %rdx
               	movl	<rip>, %ecx # <addr>
               	xorq	$0x63626163, %rcx       # imm = 0x63626163
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	leaq	<rip>, %rdx
               	movq	(%rdx), %r10
               	movq	%r10, (%rcx)
               	movzwq	0x8(%rdx), %r10
               	movw	%r10w, 0x8(%rcx)
               	movl	<rip>, %ecx # <addr>
               	movzwq	<rip>, %rdx # <addr>
               	movzbq	<rip>, %rsi # <addr>
               	movl	%ecx, <rip> # <addr>
               	movw	%dx, <rip> # <addr>
               	movb	%sil, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x3739383736353433, %rdx # imm = 0x3739383736353433
               	xorq	%rcx, %rdx
               	movzwq	<rip>, %rcx # <addr>
               	xorq	$0x3938, %rcx           # imm = 0x3938
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movl	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movw	$0x7978, <rip> # imm = 0x7978
                                                # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	movb	%cl, <rip> # <addr>
               	movsbq	<rip>, %rdx # <addr>
               	movb	%dl, <rip> # <addr>
               	movb	%cl, <rip> # <addr>
               	movb	%dl, <rip> # <addr>
               	movb	%cl, <rip> # <addr>
               	movb	%dl, <rip> # <addr>
               	movb	%cl, <rip> # <addr>
               	movb	%dl, <rip> # <addr>
               	movb	%cl, <rip> # <addr>
               	movb	%dl, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x7978797879787978, %rdx # imm = 0x7978797879787978
               	xorq	%rcx, %rdx
               	movl	<rip>, %ecx # <addr>
               	xorq	$0x79787978, %rcx       # imm = 0x79787978
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	retq
