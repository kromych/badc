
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
               	pushq	%rax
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
               	movsbq	(%rcx,%rax), %rdx
               	movb	%dl, 0x3(%rcx,%rax)
               	incq	%rax
               	cmpl	$0x9, %eax
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi
               	movl	$0xc, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	movzwq	0x8(%rax), %r10
               	movw	%r10w, 0x8(%rdi)
               	movl	<rip>, %eax # <addr>
               	movzwq	<rip>, %rcx # <addr>
               	movzbq	<rip>, %rdx # <addr>
               	movl	%eax, <rip> # <addr>
               	movw	%cx, <rip> # <addr>
               	movb	%dl, <rip> # <addr>
               	leaq	<rip>, %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	movw	$0x0, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movw	$0x7978, <rip> # imm = 0x7978
                                                # <addr>
               	movsbq	(%rcx,%rax), %rdx
               	movb	%dl, 0x2(%rcx,%rax)
               	incq	%rax
               	cmpl	$0xa, %eax
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi
               	movl	$0xc, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
