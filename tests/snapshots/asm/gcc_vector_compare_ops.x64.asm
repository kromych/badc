
gcc_vector_compare_ops.x64:	file format elf64-x86-64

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
               	subq	$0x138, %rsp            # imm = 0x138
               	leaq	(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x10(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x20(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x30(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x40(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x50(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x60(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x70(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x80(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x90(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0xa0(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0xb0(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0xc0(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0xd0(%rsp), %rax
               	leaq	<rip>, %rsi
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x108(%rsp), %rax
               	leaq	<rip>, %rsi
               	movq	(%rsi), %r10
               	movq	%r10, (%rax)
               	leaq	0x110(%rsp), %rax
               	leaq	<rip>, %rsi
               	movq	(%rsi), %r10
               	movq	%r10, (%rax)
               	movups	(%rsp), %xmm1
               	vpcmpeqb	%xmm1, %xmm1, %xmm0
               	vpextrb	$0x0, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0x8, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0x9, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0xa, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0xb, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0xc, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0xd, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0xe, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	movabsq	$0xff0000ff0000ff, %rax # imm = 0xFF0000FF0000FF
               	movq	%rax, %xmm14
               	vpextrb	$0x0, %xmm14, %esi
               	movsbq	%sil, %rsi
               	cmpq	$-0x1, %rsi
               	jne	<addr>
               	movq	%rax, %xmm14
               	vpextrb	$0x1, %xmm14, %eax
               	movsbq	%al, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movups	0x10(%rsp), %xmm0
               	vpcmpeqb	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%esi, %esi
               	movq	%rsi, %rax
               	movzbq	0x10(%rsp,%rax), %r8
               	movq	$-0x1, %r9
               	movzbq	(%rsp,%rax), %r10
               	cmpl	%r8d, %r10d
               	cmovneq	%rsi, %r9
               	movb	%r9b, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movzbq	(%rsp), %rax
               	movzbq	0x10(%rsp), %rsi
               	cmpl	%esi, %eax
               	setne	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	movzbq	0x1(%rsp), %rsi
               	movzbq	0x11(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	movzbq	0x2(%rsp), %rsi
               	movzbq	0x12(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	movzbq	0x3(%rsp), %rsi
               	movzbq	0x13(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	movzbq	0x4(%rsp), %rsi
               	movzbq	0x14(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	movzbq	0x5(%rsp), %rsi
               	movzbq	0x15(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	movzbq	0x6(%rsp), %rsi
               	movzbq	0x16(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	movzbq	0x7(%rsp), %rsi
               	movzbq	0x17(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	movzbq	0x8(%rsp), %rsi
               	movzbq	0x18(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	movzbq	0x9(%rsp), %rsi
               	movzbq	0x19(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	movzbq	0xa(%rsp), %rsi
               	movzbq	0x1a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	movzbq	0xb(%rsp), %rsi
               	movzbq	0x1b(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	movzbq	0xc(%rsp), %rsi
               	movzbq	0x1c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	movzbq	0xd(%rsp), %rsi
               	movzbq	0x1d(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	movzbq	0xe(%rsp), %rsi
               	movzbq	0x1e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	movzbq	0xf(%rsp), %rsi
               	movzbq	0x1f(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movzbq	0x10(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movzbq	(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmoveq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movzbq	(%rsp), %rax
               	movzbq	0x10(%rsp), %rsi
               	cmpl	%esi, %eax
               	setb	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	movzbq	0x1(%rsp), %rsi
               	movzbq	0x11(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	movzbq	0x2(%rsp), %rsi
               	movzbq	0x12(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	movzbq	0x3(%rsp), %rsi
               	movzbq	0x13(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	movzbq	0x4(%rsp), %rsi
               	movzbq	0x14(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	movzbq	0x5(%rsp), %rsi
               	movzbq	0x15(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	movzbq	0x6(%rsp), %rsi
               	movzbq	0x16(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	movzbq	0x7(%rsp), %rsi
               	movzbq	0x17(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	movzbq	0x8(%rsp), %rsi
               	movzbq	0x18(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	movzbq	0x9(%rsp), %rsi
               	movzbq	0x19(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	movzbq	0xa(%rsp), %rsi
               	movzbq	0x1a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	movzbq	0xb(%rsp), %rsi
               	movzbq	0x1b(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	movzbq	0xc(%rsp), %rsi
               	movzbq	0x1c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	movzbq	0xd(%rsp), %rsi
               	movzbq	0x1d(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	movzbq	0xe(%rsp), %rsi
               	movzbq	0x1e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	movzbq	0xf(%rsp), %rsi
               	movzbq	0x1f(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movzbq	0x10(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movzbq	(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmovgeq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movzbq	(%rsp), %rax
               	movzbq	0x10(%rsp), %rsi
               	cmpl	%esi, %eax
               	setbe	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	movzbq	0x1(%rsp), %rsi
               	movzbq	0x11(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	movzbq	0x2(%rsp), %rsi
               	movzbq	0x12(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	movzbq	0x3(%rsp), %rsi
               	movzbq	0x13(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	movzbq	0x4(%rsp), %rsi
               	movzbq	0x14(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	movzbq	0x5(%rsp), %rsi
               	movzbq	0x15(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	movzbq	0x6(%rsp), %rsi
               	movzbq	0x16(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	movzbq	0x7(%rsp), %rsi
               	movzbq	0x17(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	movzbq	0x8(%rsp), %rsi
               	movzbq	0x18(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	movzbq	0x9(%rsp), %rsi
               	movzbq	0x19(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	movzbq	0xa(%rsp), %rsi
               	movzbq	0x1a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	movzbq	0xb(%rsp), %rsi
               	movzbq	0x1b(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	movzbq	0xc(%rsp), %rsi
               	movzbq	0x1c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	movzbq	0xd(%rsp), %rsi
               	movzbq	0x1d(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	movzbq	0xe(%rsp), %rsi
               	movzbq	0x1e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	movzbq	0xf(%rsp), %rsi
               	movzbq	0x1f(%rsp), %rdi
               	cmpl	%edi, %esi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movzbq	0x10(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movzbq	(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmovgq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movzbq	(%rsp), %rax
               	movzbq	0x10(%rsp), %rsi
               	cmpl	%esi, %eax
               	seta	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	movzbq	0x1(%rsp), %rsi
               	movzbq	0x11(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	movzbq	0x2(%rsp), %rsi
               	movzbq	0x12(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	movzbq	0x3(%rsp), %rsi
               	movzbq	0x13(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	movzbq	0x4(%rsp), %rsi
               	movzbq	0x14(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	movzbq	0x5(%rsp), %rsi
               	movzbq	0x15(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	movzbq	0x6(%rsp), %rsi
               	movzbq	0x16(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	movzbq	0x7(%rsp), %rsi
               	movzbq	0x17(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	movzbq	0x8(%rsp), %rsi
               	movzbq	0x18(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	movzbq	0x9(%rsp), %rsi
               	movzbq	0x19(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	movzbq	0xa(%rsp), %rsi
               	movzbq	0x1a(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	movzbq	0xb(%rsp), %rsi
               	movzbq	0x1b(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	movzbq	0xc(%rsp), %rsi
               	movzbq	0x1c(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	movzbq	0xd(%rsp), %rsi
               	movzbq	0x1d(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	movzbq	0xe(%rsp), %rsi
               	movzbq	0x1e(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	movzbq	0xf(%rsp), %rsi
               	movzbq	0x1f(%rsp), %rdi
               	cmpl	%edi, %esi
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movzbq	0x10(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movzbq	(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmovleq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movzbq	(%rsp), %rax
               	movzbq	0x10(%rsp), %rsi
               	cmpl	%esi, %eax
               	setae	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	movzbq	0x1(%rsp), %rsi
               	movzbq	0x11(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	movzbq	0x2(%rsp), %rsi
               	movzbq	0x12(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	movzbq	0x3(%rsp), %rsi
               	movzbq	0x13(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	movzbq	0x4(%rsp), %rsi
               	movzbq	0x14(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	movzbq	0x5(%rsp), %rsi
               	movzbq	0x15(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	movzbq	0x6(%rsp), %rsi
               	movzbq	0x16(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	movzbq	0x7(%rsp), %rsi
               	movzbq	0x17(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	movzbq	0x8(%rsp), %rsi
               	movzbq	0x18(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	movzbq	0x9(%rsp), %rsi
               	movzbq	0x19(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	movzbq	0xa(%rsp), %rsi
               	movzbq	0x1a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	movzbq	0xb(%rsp), %rsi
               	movzbq	0x1b(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	movzbq	0xc(%rsp), %rsi
               	movzbq	0x1c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	movzbq	0xd(%rsp), %rsi
               	movzbq	0x1d(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	movzbq	0xe(%rsp), %rsi
               	movzbq	0x1e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	movzbq	0xf(%rsp), %rsi
               	movzbq	0x1f(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movzbq	0x10(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movzbq	(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmovlq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x20(%rsp), %xmm0
               	movups	0x30(%rsp), %xmm1
               	vpcmpeqb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%eax, %eax
               	movsbq	0x30(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movsbq	0x20(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmovneq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movsbq	0x20(%rsp), %rax
               	movsbq	0x30(%rsp), %rsi
               	cmpl	%esi, %eax
               	setne	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	movsbq	0x21(%rsp), %rsi
               	movsbq	0x31(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	movsbq	0x22(%rsp), %rsi
               	movsbq	0x32(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	movsbq	0x23(%rsp), %rsi
               	movsbq	0x33(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	movsbq	0x24(%rsp), %rsi
               	movsbq	0x34(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	movsbq	0x25(%rsp), %rsi
               	movsbq	0x35(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	movsbq	0x26(%rsp), %rsi
               	movsbq	0x36(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	movsbq	0x27(%rsp), %rsi
               	movsbq	0x37(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	movsbq	0x28(%rsp), %rsi
               	movsbq	0x38(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	movsbq	0x29(%rsp), %rsi
               	movsbq	0x39(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	movsbq	0x2a(%rsp), %rsi
               	movsbq	0x3a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	movsbq	0x2b(%rsp), %rsi
               	movsbq	0x3b(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	movsbq	0x2c(%rsp), %rsi
               	movsbq	0x3c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	movsbq	0x2d(%rsp), %rsi
               	movsbq	0x3d(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	movsbq	0x2e(%rsp), %rsi
               	movsbq	0x3e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	movsbq	0x2f(%rsp), %rsi
               	movsbq	0x3f(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movsbq	0x30(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movsbq	0x20(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmoveq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x30(%rsp), %xmm0
               	movups	0x20(%rsp), %xmm1
               	vpcmpgtb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%eax, %eax
               	movsbq	0x30(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movsbq	0x20(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmovgeq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movsbq	0x20(%rsp), %rax
               	movsbq	0x30(%rsp), %rsi
               	cmpl	%esi, %eax
               	setle	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	movsbq	0x21(%rsp), %rsi
               	movsbq	0x31(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	movsbq	0x22(%rsp), %rsi
               	movsbq	0x32(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	movsbq	0x23(%rsp), %rsi
               	movsbq	0x33(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	movsbq	0x24(%rsp), %rsi
               	movsbq	0x34(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	movsbq	0x25(%rsp), %rsi
               	movsbq	0x35(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	movsbq	0x26(%rsp), %rsi
               	movsbq	0x36(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	movsbq	0x27(%rsp), %rsi
               	movsbq	0x37(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	movsbq	0x28(%rsp), %rsi
               	movsbq	0x38(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	movsbq	0x29(%rsp), %rsi
               	movsbq	0x39(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	movsbq	0x2a(%rsp), %rsi
               	movsbq	0x3a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	movsbq	0x2b(%rsp), %rsi
               	movsbq	0x3b(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	movsbq	0x2c(%rsp), %rsi
               	movsbq	0x3c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	movsbq	0x2d(%rsp), %rsi
               	movsbq	0x3d(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	movsbq	0x2e(%rsp), %rsi
               	movsbq	0x3e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	movsbq	0x2f(%rsp), %rsi
               	movsbq	0x3f(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movsbq	0x30(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movsbq	0x20(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmovgq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x20(%rsp), %xmm0
               	movups	0x30(%rsp), %xmm1
               	vpcmpgtb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%eax, %eax
               	movsbq	0x30(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movsbq	0x20(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmovleq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movsbq	0x20(%rsp), %rax
               	movsbq	0x30(%rsp), %rsi
               	cmpl	%esi, %eax
               	setge	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	movsbq	0x21(%rsp), %rsi
               	movsbq	0x31(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	movsbq	0x22(%rsp), %rsi
               	movsbq	0x32(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	movsbq	0x23(%rsp), %rsi
               	movsbq	0x33(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	movsbq	0x24(%rsp), %rsi
               	movsbq	0x34(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	movsbq	0x25(%rsp), %rsi
               	movsbq	0x35(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	movsbq	0x26(%rsp), %rsi
               	movsbq	0x36(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	movsbq	0x27(%rsp), %rsi
               	movsbq	0x37(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	movsbq	0x28(%rsp), %rsi
               	movsbq	0x38(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	movsbq	0x29(%rsp), %rsi
               	movsbq	0x39(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	movsbq	0x2a(%rsp), %rsi
               	movsbq	0x3a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	movsbq	0x2b(%rsp), %rsi
               	movsbq	0x3b(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	movsbq	0x2c(%rsp), %rsi
               	movsbq	0x3c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	movsbq	0x2d(%rsp), %rsi
               	movsbq	0x3d(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	movsbq	0x2e(%rsp), %rsi
               	movsbq	0x3e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	movsbq	0x2f(%rsp), %rsi
               	movsbq	0x3f(%rsp), %rdi
               	cmpl	%edi, %esi
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movsbq	0x30(%rsp,%rax), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movsbq	0x20(%rsp,%rax), %r8
               	cmpl	%edx, %r8d
               	cmovlq	%rdi, %rsi
               	movb	%sil, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x40(%rsp), %xmm0
               	movups	0x50(%rsp), %xmm1
               	vpcmpeqw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%eax, %eax
               	movzwq	0x50(%rsp,%rax,2), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movzwq	0x40(%rsp,%rax,2), %r8
               	cmpl	%edx, %r8d
               	cmovneq	%rdi, %rsi
               	movw	%si, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movzwq	0x40(%rsp), %rax
               	movzwq	0x50(%rsp), %rsi
               	cmpl	%esi, %eax
               	setb	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movw	%si, 0xe0(%rsp)
               	movzwq	0x42(%rsp), %rsi
               	movzwq	0x52(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe2(%rsp)
               	movzwq	0x44(%rsp), %rsi
               	movzwq	0x54(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe4(%rsp)
               	movzwq	0x46(%rsp), %rsi
               	movzwq	0x56(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe6(%rsp)
               	movzwq	0x48(%rsp), %rsi
               	movzwq	0x58(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe8(%rsp)
               	movzwq	0x4a(%rsp), %rsi
               	movzwq	0x5a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xea(%rsp)
               	movzwq	0x4c(%rsp), %rsi
               	movzwq	0x5c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xec(%rsp)
               	movzwq	0x4e(%rsp), %rsi
               	movzwq	0x5e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xee(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movzwq	0x50(%rsp,%rax,2), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movzwq	0x40(%rsp,%rax,2), %r8
               	cmpl	%edx, %r8d
               	cmovgeq	%rdi, %rsi
               	movw	%si, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0xe0(%rsp), %rdx
               	movzwq	%cs:0x40(%rsp), %rax
               	movzwq	0x50(%rsp), %rsi
               	cmpl	%esi, %eax
               	setae	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movw	%si, 0xe0(%rsp)
               	movzwq	0x42(%rsp), %rsi
               	movzwq	0x52(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe2(%rsp)
               	movzwq	0x44(%rsp), %rsi
               	movzwq	0x54(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe4(%rsp)
               	movzwq	0x46(%rsp), %rsi
               	movzwq	0x56(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe6(%rsp)
               	movzwq	0x48(%rsp), %rsi
               	movzwq	0x58(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe8(%rsp)
               	movzwq	0x4a(%rsp), %rsi
               	movzwq	0x5a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xea(%rsp)
               	movzwq	0x4c(%rsp), %rsi
               	movzwq	0x5c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xec(%rsp)
               	movzwq	0x4e(%rsp), %rsi
               	movzwq	0x5e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xee(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movzwq	0x50(%rsp,%rax,2), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movzwq	0x40(%rsp,%rax,2), %r8
               	cmpl	%edx, %r8d
               	cmovlq	%rdi, %rsi
               	movw	%si, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movswq	0x60(%rsp), %rax
               	movswq	0x70(%rsp), %rsi
               	cmpl	%esi, %eax
               	setne	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movw	%si, 0xe0(%rsp)
               	movswq	0x62(%rsp), %rsi
               	movswq	0x72(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe2(%rsp)
               	movswq	0x64(%rsp), %rsi
               	movswq	0x74(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe4(%rsp)
               	movswq	0x66(%rsp), %rsi
               	movswq	0x76(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe6(%rsp)
               	movswq	0x68(%rsp), %rsi
               	movswq	0x78(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe8(%rsp)
               	movswq	0x6a(%rsp), %rsi
               	movswq	0x7a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xea(%rsp)
               	movswq	0x6c(%rsp), %rsi
               	movswq	0x7c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xec(%rsp)
               	movswq	0x6e(%rsp), %rsi
               	movswq	0x7e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xee(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movswq	0x70(%rsp,%rax,2), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movswq	0x60(%rsp,%rax,2), %r8
               	cmpl	%edx, %r8d
               	cmoveq	%rdi, %rsi
               	movw	%si, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0xe0(%rsp), %rdx
               	movswq	%cs:0x60(%rsp), %rax
               	movswq	0x70(%rsp), %rsi
               	cmpl	%esi, %eax
               	setle	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movw	%si, 0xe0(%rsp)
               	movswq	0x62(%rsp), %rsi
               	movswq	0x72(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe2(%rsp)
               	movswq	0x64(%rsp), %rsi
               	movswq	0x74(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe4(%rsp)
               	movswq	0x66(%rsp), %rsi
               	movswq	0x76(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe6(%rsp)
               	movswq	0x68(%rsp), %rsi
               	movswq	0x78(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xe8(%rsp)
               	movswq	0x6a(%rsp), %rsi
               	movswq	0x7a(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xea(%rsp)
               	movswq	0x6c(%rsp), %rsi
               	movswq	0x7c(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xec(%rsp)
               	movswq	0x6e(%rsp), %rsi
               	movswq	0x7e(%rsp), %rdi
               	cmpl	%edi, %esi
               	setle	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movw	%si, 0xee(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movswq	0x70(%rsp,%rax,2), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movswq	0x60(%rsp,%rax,2), %r8
               	cmpl	%edx, %r8d
               	cmovgq	%rdi, %rsi
               	movw	%si, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpcmpgtw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%eax, %eax
               	movswq	0x70(%rsp,%rax,2), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	movswq	0x60(%rsp,%rax,2), %r8
               	cmpl	%edx, %r8d
               	cmovleq	%rdi, %rsi
               	movw	%si, 0x120(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	xorl	%eax, %eax
               	movq	%rcx, 0xe0(%rsp)
               	movq	$0x0, 0xe8(%rsp)
               	leaq	0xf0(%rsp), %rcx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	movl	$0xffffffff, %esi       # imm = 0xFFFFFFFF
               	movq	%rsi, 0x120(%rsp)
               	movq	$0x0, 0x128(%rsp)
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovq	<rip>, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%eax, %eax
               	movabsq	$-0x100000000, %rsi     # imm = 0xFFFFFFFF00000000
               	movq	%rsi, 0x120(%rsp)
               	movq	$0x0, 0x128(%rsp)
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x90(%rsp), %xmm0
               	movups	0x80(%rsp), %xmm1
               	vpcmpgtd	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0xe0(%rsp)
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpl	%ecx, %eax
               	cmovgeq	%rsi, %rdx
               	movl	%edx, 0x120(%rsp)
               	movl	0x94(%rsp), %eax
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpl	%eax, 0x84(%rsp)
               	cmovgeq	%rsi, %rdx
               	movl	%edx, 0x124(%rsp)
               	movl	0x98(%rsp), %eax
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpl	%eax, 0x88(%rsp)
               	cmovgeq	%rsi, %rdx
               	movl	%edx, 0x128(%rsp)
               	movl	0x9c(%rsp), %eax
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpl	%eax, 0x8c(%rsp)
               	cmovgeq	%rsi, %rdx
               	movl	%edx, 0x12c(%rsp)
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rax
               	movl	0x80(%rsp), %ecx
               	cmpl	0x90(%rsp), %ecx
               	setge	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	movl	%ecx, 0xe0(%rsp)
               	movl	0x84(%rsp), %ecx
               	cmpl	0x94(%rsp), %ecx
               	setge	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	movl	%ecx, 0xe4(%rsp)
               	movl	0x88(%rsp), %ecx
               	cmpl	0x98(%rsp), %ecx
               	setge	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	movl	%ecx, 0xe8(%rsp)
               	movl	0x8c(%rsp), %ecx
               	cmpl	0x9c(%rsp), %ecx
               	setge	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	movl	%ecx, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movl	0x90(%rsp), %eax
               	movq	$-0x1, %rcx
               	xorl	%edx, %edx
               	cmpl	%eax, 0x80(%rsp)
               	cmovlq	%rdx, %rcx
               	movl	%ecx, 0x120(%rsp)
               	movl	0x94(%rsp), %eax
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpl	%eax, 0x84(%rsp)
               	cmovlq	%rsi, %rdx
               	movl	%edx, 0x124(%rsp)
               	movl	0x98(%rsp), %eax
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpl	%eax, 0x88(%rsp)
               	cmovlq	%rsi, %rdx
               	movl	%edx, 0x128(%rsp)
               	movl	0x9c(%rsp), %eax
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpl	%eax, 0x8c(%rsp)
               	cmovlq	%rsi, %rdx
               	movl	%edx, 0x12c(%rsp)
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movl	0x80(%rsp), %eax
               	cmpl	0x90(%rsp), %eax
               	setne	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movl	%esi, 0xe0(%rsp)
               	movl	0x84(%rsp), %esi
               	cmpl	0x94(%rsp), %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe4(%rsp)
               	movl	0x88(%rsp), %esi
               	cmpl	0x98(%rsp), %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe8(%rsp)
               	movl	0x8c(%rsp), %esi
               	cmpl	0x9c(%rsp), %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movl	0x90(%rsp,%rax,4), %edx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	cmpl	%edx, 0x80(%rsp,%rax,4)
               	cmoveq	%rdi, %rsi
               	movl	%esi, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	$-0x1, 0xe0(%rsp)
               	movq	%rax, 0xe8(%rsp)
               	movq	0xb0(%rsp,%rax,8), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	cmpq	%rdx, 0xa0(%rsp,%rax,8)
               	cmovaeq	%rdi, %rsi
               	movq	%rsi, 0x120(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	%rax, 0xe0(%rsp)
               	movq	%rax, 0xe8(%rsp)
               	movq	0xb0(%rsp,%rax,8), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	cmpq	%rdx, 0xa0(%rsp,%rax,8)
               	cmovbeq	%rdi, %rsi
               	movq	%rsi, 0x120(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xd0(%rsp), %xmm0
               	movups	0xc0(%rsp), %xmm1
               	vpcmpgtq	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%eax, %eax
               	movq	0xd0(%rsp,%rax,8), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	cmpq	%rdx, 0xc0(%rsp,%rax,8)
               	cmovgeq	%rdi, %rsi
               	movq	%rsi, 0x120(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xc0(%rsp), %xmm0
               	movups	0xd0(%rsp), %xmm1
               	vpcmpeqq	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%eax, %eax
               	movq	0xd0(%rsp,%rax,8), %rdx
               	movq	$-0x1, %rsi
               	xorl	%edi, %edi
               	cmpq	%rdx, 0xc0(%rsp,%rax,8)
               	cmovneq	%rdi, %rsi
               	movq	%rsi, 0x120(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0xff0000ff, 0x118(%rsp) # imm = 0xFF0000FF
               	movl	$0xff0000, 0x11c(%rsp)  # imm = 0xFF0000
               	movzbq	0x110(%rsp,%rax), %rsi
               	movq	$-0x1, %rdi
               	xorl	%r8d, %r8d
               	movzbq	0x108(%rsp,%rax), %r9
               	cmpl	%esi, %r9d
               	cmovgeq	%r8, %rdi
               	movb	%dil, 0x128(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x118(%rsp,%rax), %rdi
               	movzbq	0x128(%rsp,%rax), %r8
               	cmpl	%r8d, %edi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	0x128(%rsp), %rax
               	leaq	<rip>, %rdx
               	movl	(%rdx), %r10d
               	movl	%r10d, (%rax)
               	leaq	0xc0(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0xd0(%rsp), %rsi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rsi)
               	movss	0x128(%rsp), %xmm0
               	movss	%xmm0, 0xc8(%rsp)
               	leaq	0xe0(%rsp), %rdi
               	movss	0xc0(%rsp), %xmm1
               	movss	0xd0(%rsp), %xmm2
               	ucomiss	%xmm2, %xmm1
               	sete	%r8b
               	movzbq	%r8b, %r8
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	xorl	%eax, %eax
               	negl	%r8d
               	movl	%r8d, 0xe0(%rsp)
               	movss	0xc4(%rsp), %xmm1
               	movss	0xd4(%rsp), %xmm2
               	ucomiss	%xmm2, %xmm1
               	sete	%r8b
               	movzbq	%r8b, %r8
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	negl	%r8d
               	movl	%r8d, 0xe4(%rsp)
               	movss	0xd8(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	sete	%r8b
               	movzbq	%r8b, %r8
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	negl	%r8d
               	movl	%r8d, 0xe8(%rsp)
               	movss	0xcc(%rsp), %xmm0
               	movss	0xdc(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	sete	%r8b
               	movzbq	%r8b, %r8
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	negl	%r8d
               	movl	%r8d, 0xec(%rsp)
               	leaq	0xf0(%rsp), %r8
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%r8)
               	movss	0xd0(%rsp,%rax,4), %xmm0
               	movq	$-0x1, %rdi
               	xorl	%r8d, %r8d
               	movss	0xc0(%rsp,%rax,4), %xmm1
               	ucomiss	%xmm0, %xmm1
               	cmovneq	%r8, %rdi
               	cmovpq	%r8, %rdi
               	movl	%edi, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xc0(%rsp), %r8
               	leaq	0xd0(%rsp), %r9
               	leaq	0xe0(%rsp), %rdx
               	movss	0xc0(%rsp), %xmm0
               	movss	0xd0(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%sil
               	movzbq	%sil, %rsi
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movl	%esi, 0xe0(%rsp)
               	movss	0xc4(%rsp), %xmm0
               	movss	0xd4(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%sil
               	movzbq	%sil, %rsi
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rsi
               	negl	%esi
               	movl	%esi, 0xe4(%rsp)
               	movss	0xc8(%rsp), %xmm0
               	movss	0xd8(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%sil
               	movzbq	%sil, %rsi
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rsi
               	negl	%esi
               	movl	%esi, 0xe8(%rsp)
               	movss	0xcc(%rsp), %xmm0
               	movss	0xdc(%rsp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	setne	%sil
               	movzbq	%sil, %rsi
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rsi
               	negl	%esi
               	movl	%esi, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movss	0xd0(%rsp,%rax,4), %xmm0
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	movss	0xc0(%rsp,%rax,4), %xmm1
               	ucomiss	%xmm0, %xmm1
               	movq	%rsi, %r10
               	cmovpq	%rdx, %r10
               	cmoveq	%r10, %rdx
               	movl	%edx, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0xc0(%rsp), %r8
               	leaq	0xd0(%rsp), %r9
               	leaq	0xe0(%rsp), %rdx
               	movss	0xc0(%rsp), %xmm0
               	movss	0xd0(%rsp), %xmm1
               	comiss	%xmm0, %xmm1
               	seta	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movl	%esi, 0xe0(%rsp)
               	movss	0xc4(%rsp), %xmm0
               	movss	0xd4(%rsp), %xmm1
               	comiss	%xmm0, %xmm1
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe4(%rsp)
               	movss	0xc8(%rsp), %xmm0
               	movss	0xd8(%rsp), %xmm1
               	comiss	%xmm0, %xmm1
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe8(%rsp)
               	movss	0xcc(%rsp), %xmm0
               	movss	0xdc(%rsp), %xmm1
               	comiss	%xmm0, %xmm1
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movss	0xd0(%rsp,%rax,4), %xmm0
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	movss	0xc0(%rsp,%rax,4), %xmm1
               	comiss	%xmm1, %xmm0
               	cmovbeq	%rsi, %rdx
               	movl	%edx, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0xc0(%rsp), %r8
               	leaq	0xd0(%rsp), %r9
               	leaq	0xe0(%rsp), %rdx
               	movss	0xc0(%rsp), %xmm0
               	movss	0xd0(%rsp), %xmm1
               	comiss	%xmm0, %xmm1
               	setae	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movl	%esi, 0xe0(%rsp)
               	movss	0xc4(%rsp), %xmm0
               	movss	0xd4(%rsp), %xmm1
               	comiss	%xmm0, %xmm1
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe4(%rsp)
               	movss	0xc8(%rsp), %xmm0
               	movss	0xd8(%rsp), %xmm1
               	comiss	%xmm0, %xmm1
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe8(%rsp)
               	movss	0xcc(%rsp), %xmm0
               	movss	0xdc(%rsp), %xmm1
               	comiss	%xmm0, %xmm1
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movss	0xd0(%rsp,%rax,4), %xmm0
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	movss	0xc0(%rsp,%rax,4), %xmm1
               	comiss	%xmm1, %xmm0
               	cmovbq	%rsi, %rdx
               	movl	%edx, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0xc0(%rsp), %r8
               	leaq	0xd0(%rsp), %r9
               	leaq	0xe0(%rsp), %rdx
               	movss	0xc0(%rsp), %xmm0
               	movss	0xd0(%rsp), %xmm1
               	comiss	%xmm1, %xmm0
               	seta	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movl	%esi, 0xe0(%rsp)
               	movss	0xc4(%rsp), %xmm0
               	movss	0xd4(%rsp), %xmm1
               	comiss	%xmm1, %xmm0
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe4(%rsp)
               	movss	0xc8(%rsp), %xmm0
               	movss	0xd8(%rsp), %xmm1
               	comiss	%xmm1, %xmm0
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe8(%rsp)
               	movss	0xcc(%rsp), %xmm0
               	movss	0xdc(%rsp), %xmm1
               	comiss	%xmm1, %xmm0
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movss	0xd0(%rsp,%rax,4), %xmm0
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	movss	0xc0(%rsp,%rax,4), %xmm1
               	comiss	%xmm0, %xmm1
               	cmovbeq	%rsi, %rdx
               	movl	%edx, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0xc0(%rsp), %r8
               	leaq	0xd0(%rsp), %r9
               	leaq	0xe0(%rsp), %rdx
               	movss	0xc0(%rsp), %xmm0
               	movss	0xd0(%rsp), %xmm1
               	comiss	%xmm1, %xmm0
               	setae	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movl	%esi, 0xe0(%rsp)
               	movss	0xc4(%rsp), %xmm0
               	movss	0xd4(%rsp), %xmm1
               	comiss	%xmm1, %xmm0
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe4(%rsp)
               	movss	0xc8(%rsp), %xmm0
               	movss	0xd8(%rsp), %xmm1
               	comiss	%xmm1, %xmm0
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe8(%rsp)
               	movss	0xcc(%rsp), %xmm0
               	movss	0xdc(%rsp), %xmm1
               	comiss	%xmm1, %xmm0
               	setae	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movss	0xd0(%rsp,%rax,4), %xmm0
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	movss	0xc0(%rsp,%rax,4), %xmm1
               	comiss	%xmm0, %xmm1
               	cmovbq	%rsi, %rdx
               	movl	%edx, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0xc0(%rsp), %r8
               	leaq	0xe0(%rsp), %rdx
               	movss	0xc0(%rsp), %xmm0
               	comiss	<rip>, %xmm0
               	seta	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movl	%esi, 0xe0(%rsp)
               	movss	0xc4(%rsp), %xmm0
               	comiss	<rip>, %xmm0
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe4(%rsp)
               	movss	0xc8(%rsp), %xmm0
               	comiss	<rip>, %xmm0
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe8(%rsp)
               	movss	0xcc(%rsp), %xmm0
               	comiss	<rip>, %xmm0
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	movss	0xc0(%rsp,%rax,4), %xmm0
               	comiss	<rip>, %xmm0
               	cmovbeq	%rsi, %rdx
               	movl	%edx, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	%cs:0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x128(%rsp), %rax
               	leaq	<rip>, %rdx
               	movq	(%rdx), %r10
               	movq	%r10, (%rax)
               	leaq	0xc0(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0xd0(%rsp), %rsi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rsi)
               	movsd	0x128(%rsp), %xmm0
               	movsd	%xmm0, 0xc8(%rsp)
               	leaq	0xe0(%rsp), %rdi
               	movsd	0xc0(%rsp), %xmm1
               	movsd	0xd0(%rsp), %xmm2
               	ucomisd	%xmm2, %xmm1
               	sete	%r8b
               	movzbq	%r8b, %r8
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	xorl	%eax, %eax
               	negq	%r8
               	movq	%r8, 0xe0(%rsp)
               	movsd	0xd8(%rsp), %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%r8b
               	movzbq	%r8b, %r8
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	negq	%r8
               	movq	%r8, 0xe8(%rsp)
               	leaq	0xf0(%rsp), %r8
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%r8)
               	vmovq	0xd0(%rsp,%rax,8), %xmm0
               	movq	$-0x1, %rdi
               	xorl	%r8d, %r8d
               	vmovq	0xc0(%rsp,%rax,8), %xmm1
               	ucomisd	%xmm0, %xmm1
               	cmovneq	%r8, %rdi
               	cmovpq	%r8, %rdi
               	movq	%rdi, 0x120(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movsd	0xc0(%rsp), %xmm0
               	movsd	0xd0(%rsp), %xmm1
               	ucomisd	%xmm1, %xmm0
               	setne	%sil
               	movzbq	%sil, %rsi
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rsi
               	xorl	%eax, %eax
               	negq	%rsi
               	movq	%rsi, 0xe0(%rsp)
               	movsd	0xc8(%rsp), %xmm0
               	movsd	0xd8(%rsp), %xmm1
               	ucomisd	%xmm1, %xmm0
               	setne	%sil
               	movzbq	%sil, %rsi
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rsi
               	negq	%rsi
               	movq	%rsi, 0xe8(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	vmovq	0xd0(%rsp,%rax,8), %xmm0
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	vmovq	0xc0(%rsp,%rax,8), %xmm1
               	ucomisd	%xmm0, %xmm1
               	movq	%rsi, %r10
               	cmovpq	%rdx, %r10
               	cmoveq	%r10, %rdx
               	movq	%rdx, 0x120(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	movsd	0xc0(%rsp), %xmm0
               	movsd	0xd0(%rsp), %xmm1
               	comisd	%xmm0, %xmm1
               	seta	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negq	%rsi
               	movq	%rsi, 0xe0(%rsp)
               	movsd	0xc8(%rsp), %xmm0
               	movsd	0xd8(%rsp), %xmm1
               	comisd	%xmm0, %xmm1
               	seta	%sil
               	movzbq	%sil, %rsi
               	negq	%rsi
               	movq	%rsi, 0xe8(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	vmovq	0xd0(%rsp,%rax,8), %xmm0
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	vmovq	0xc0(%rsp,%rax,8), %xmm1
               	comisd	%xmm1, %xmm0
               	cmovbeq	%rsi, %rdx
               	movq	%rdx, 0x120(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	cmpb	$0x64, (%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	cmpb	$0x64, 0x1(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	cmpb	$0x64, 0x2(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	cmpb	$0x64, 0x3(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	cmpb	$0x64, 0x4(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	cmpb	$0x64, 0x5(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	cmpb	$0x64, 0x6(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	cmpb	$0x64, 0x7(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	cmpb	$0x64, 0x8(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	cmpb	$0x64, 0x9(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	cmpb	$0x64, 0xa(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	cmpb	$0x64, 0xb(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	cmpb	$0x64, 0xc(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	cmpb	$0x64, 0xd(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	cmpb	$0x64, 0xe(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	cmpb	$0x64, 0xf(%rsp)
               	seta	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	$0x64, %edi
               	cmovleq	%rsi, %rdx
               	movb	%dl, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	cmpb	$0x3, (%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	cmpb	$0x3, 0x1(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	cmpb	$0x3, 0x2(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	cmpb	$0x3, 0x3(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	cmpb	$0x3, 0x4(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	cmpb	$0x3, 0x5(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	cmpb	$0x3, 0x6(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	cmpb	$0x3, 0x7(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	cmpb	$0x3, 0x8(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	cmpb	$0x3, 0x9(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	cmpb	$0x3, 0xa(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	cmpb	$0x3, 0xb(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	cmpb	$0x3, 0xc(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	cmpb	$0x3, 0xd(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	cmpb	$0x3, 0xe(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	cmpb	$0x3, 0xf(%rsp)
               	sete	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpb	$0x3, (%rsp,%rax)
               	cmovneq	%rsi, %rdx
               	movb	%dl, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	cmpb	$-0x1, (%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	cmpb	$-0x1, 0x1(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	cmpb	$-0x1, 0x2(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	cmpb	$-0x1, 0x3(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	cmpb	$-0x1, 0x4(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	cmpb	$-0x1, 0x5(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	cmpb	$-0x1, 0x6(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	cmpb	$-0x1, 0x7(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	cmpb	$-0x1, 0x8(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	cmpb	$-0x1, 0x9(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	cmpb	$-0x1, 0xa(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	cmpb	$-0x1, 0xb(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	cmpb	$-0x1, 0xc(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	cmpb	$-0x1, 0xd(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	cmpb	$-0x1, 0xe(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	cmpb	$-0x1, 0xf(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	$0xff, %edi
               	cmovgeq	%rsi, %rdx
               	movb	%dl, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	$-0x5, %rax
               	leaq	0xe0(%rsp), %rsi
               	movsbq	0x20(%rsp), %rcx
               	cmpl	%eax, %ecx
               	setg	%dil
               	movzbq	%dil, %rdi
               	xorl	%ecx, %ecx
               	negl	%edi
               	movb	%dil, 0xe0(%rsp)
               	movsbq	0x21(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xe1(%rsp)
               	movsbq	0x22(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xe2(%rsp)
               	movsbq	0x23(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xe3(%rsp)
               	movsbq	0x24(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xe4(%rsp)
               	movsbq	0x25(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xe5(%rsp)
               	movsbq	0x26(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xe6(%rsp)
               	movsbq	0x27(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xe7(%rsp)
               	movsbq	0x28(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xe8(%rsp)
               	movsbq	0x29(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xe9(%rsp)
               	movsbq	0x2a(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xea(%rsp)
               	movsbq	0x2b(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xeb(%rsp)
               	movsbq	0x2c(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xec(%rsp)
               	movsbq	0x2d(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xed(%rsp)
               	movsbq	0x2e(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%dil
               	movzbq	%dil, %rdi
               	negl	%edi
               	movb	%dil, 0xee(%rsp)
               	movsbq	0x2f(%rsp), %rdi
               	cmpl	%eax, %edi
               	setg	%al
               	movzbq	%al, %rax
               	negl	%eax
               	movb	%al, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rax
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	movq	$-0x1, %rax
               	xorl	%esi, %esi
               	cmpb	$-0x5, 0x20(%rsp,%rcx)
               	cmovleq	%rsi, %rax
               	movb	%al, 0x120(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0xe0(%rsp), %rdx
               	cmpl	$0x0, 0x80(%rsp)
               	setl	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe0(%rsp)
               	cmpl	$0x0, 0x84(%rsp)
               	setl	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe4(%rsp)
               	cmpl	$0x0, 0x88(%rsp)
               	setl	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe8(%rsp)
               	cmpl	$0x0, 0x8c(%rsp)
               	setl	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpl	$0x0, 0x80(%rsp,%rax,4)
               	cmovgeq	%rsi, %rdx
               	movl	%edx, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	$-0x1, 0xe0(%rsp)
               	movq	$-0x1, 0xe8(%rsp)
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpq	$0x5, 0xa0(%rsp,%rax,8)
               	cmoveq	%rsi, %rdx
               	movq	%rdx, 0x120(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xe0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdx
               	cmpb	$0x64, (%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	xorl	%eax, %eax
               	negl	%esi
               	movb	%sil, 0xe0(%rsp)
               	cmpb	$0x64, 0x1(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe1(%rsp)
               	cmpb	$0x64, 0x2(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe2(%rsp)
               	cmpb	$0x64, 0x3(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe3(%rsp)
               	cmpb	$0x64, 0x4(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe4(%rsp)
               	cmpb	$0x64, 0x5(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe5(%rsp)
               	cmpb	$0x64, 0x6(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe6(%rsp)
               	cmpb	$0x64, 0x7(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe7(%rsp)
               	cmpb	$0x64, 0x8(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe8(%rsp)
               	cmpb	$0x64, 0x9(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xe9(%rsp)
               	cmpb	$0x64, 0xa(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xea(%rsp)
               	cmpb	$0x64, 0xb(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xeb(%rsp)
               	cmpb	$0x64, 0xc(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xec(%rsp)
               	cmpb	$0x64, 0xd(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xed(%rsp)
               	cmpb	$0x64, 0xe(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xee(%rsp)
               	cmpb	$0x64, 0xf(%rsp)
               	setb	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movb	%sil, 0xef(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	$0x64, %edi
               	cmovgeq	%rsi, %rdx
               	movb	%dl, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0xe0(%rsp), %rdx
               	cmpl	$0x0, 0x80(%rsp)
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe0(%rsp)
               	cmpl	$0x0, 0x84(%rsp)
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe4(%rsp)
               	cmpl	$0x0, 0x88(%rsp)
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xe8(%rsp)
               	cmpl	$0x0, 0x8c(%rsp)
               	setge	%sil
               	movzbq	%sil, %rsi
               	negl	%esi
               	movl	%esi, 0xec(%rsp)
               	leaq	0xf0(%rsp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	$-0x1, %rdx
               	xorl	%esi, %esi
               	cmpl	$0x0, 0x80(%rsp,%rax,4)
               	cmovlq	%rsi, %rdx
               	movl	%edx, 0x120(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0xf0(%rsp,%rax), %rsi
               	movzbq	0x120(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vpbroadcastq	<rip>, %xmm0
               	vpand	<rip>, %xmm0, %xmm1
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vpxor	%xmm2, %xmm0, %xmm0
               	vpand	<rip>, %xmm0, %xmm0
               	vpor	%xmm0, %xmm1, %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x1, %rax
               	jne	<addr>
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x4, %rax
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x8, %rax
               	je	<addr>
               	movl	$0x33, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	xorl	%eax, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x31, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x30, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x2f, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x2e, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x2d, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x2c, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x2b, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x2a, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x29, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x28, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x27, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x26, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x25, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x24, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x23, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x22, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x21, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x20, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x1f, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x1e, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x1d, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x1c, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x1b, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x1a, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x19, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x18, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x17, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x16, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x15, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x14, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x13, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x12, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x11, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x10, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0xf, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0xe, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0xd, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0xc, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0xb, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0xa, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x9, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x8, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x7, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x6, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x5, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
               	movl	$0x4, %eax
               	addq	$0x138, %rsp            # imm = 0x138
               	retq
