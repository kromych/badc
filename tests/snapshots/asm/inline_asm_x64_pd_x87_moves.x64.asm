
inline_asm_x64_pd_x87_moves.x64:	file format elf64-x86-64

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
               	subq	$0x78, %rsp
               	movapd	<rip>, %xmm1 # <addr>
               	movapd	%xmm1, %xmm2
               	movapd	%xmm2, <rip> # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x20(%rsp), %rax
               	fld1
               	fstpl	(%rax)
               	leaq	0x28(%rsp), %rax
               	fldz
               	fstpl	(%rax)
               	leaq	0x30(%rsp), %rax
               	fldpi
               	fstpl	(%rax)
               	leaq	0x38(%rsp), %rax
               	fldl2t
               	fstpl	(%rax)
               	leaq	0x48(%rsp), %rax
               	fldl2e
               	fstpl	(%rax)
               	leaq	0x58(%rsp), %rax
               	fldlg2
               	fstpl	(%rax)
               	leaq	0x68(%rsp), %rax
               	fldln2
               	fstpl	(%rax)
               	movsd	0x20(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movsd	0x28(%rsp), %xmm0
               	xorl	%eax, %eax
               	movq	%rax, %xmm15
               	ucomisd	%xmm15, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movss	%xmm0, 0x8(%rsp)
               	movl	$0x0, 0x10(%rsp)
               	movl	$0x0, 0x18(%rsp)
               	movsd	<rip>, %xmm1 # <addr>
               	movsd	%xmm1, 0x20(%rsp)
               	movq	$0x0, 0x28(%rsp)
               	movq	$0x0, 0x30(%rsp)
               	leaq	0x10(%rsp), %rax
               	leaq	0x30(%rsp), %rcx
               	leaq	0x8(%rsp), %rdx
               	flds	(%rdx)
               	fsts	(%rax)
               	fstpl	(%rcx)
               	leaq	0x28(%rsp), %rax
               	leaq	0x18(%rsp), %rcx
               	leaq	0x20(%rsp), %rdx
               	fldl	(%rdx)
               	fstl	(%rax)
               	fstps	(%rcx)
               	movss	0x10(%rsp), %xmm1
               	ucomiss	%xmm0, %xmm1
               	jp	<addr>
               	jne	<addr>
               	movsd	0x30(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movsd	0x28(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movss	0x18(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x78, %rsp
               	retq
               	leaq	0x40(%rsp), %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	movzwq	0x8(%rcx), %r10
               	movw	%r10w, 0x8(%rax)
               	movq	$0x0, 0x38(%rsp)
               	movabsq	$-0x5555555555555556, %rax # imm = 0xAAAAAAAAAAAAAAAA
               	movq	%rax, 0x50(%rsp)
               	movw	$0xaaaa, 0x58(%rsp)     # imm = 0xAAAA
               	leaq	0x50(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	fldt	(%rcx)
               	fstpt	(%rax)
               	leaq	0x38(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	fldt	(%rcx)
               	fstpl	(%rax)
               	leaq	0x60(%rsp), %rax
               	fld1
               	fstpt	(%rax)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0xa, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movsd	0x38(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	leaq	0x60(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movsd	0x30(%rsp), %xmm0
               	vsubsd	<rip>, %xmm0, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	movsd	0x38(%rsp), %xmm0
               	vsubsd	<rip>, %xmm0, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	movsd	0x48(%rsp), %xmm0
               	vsubsd	<rip>, %xmm0, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	movsd	0x58(%rsp), %xmm0
               	vsubsd	<rip>, %xmm0, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	movsd	0x68(%rsp), %xmm0
               	vsubsd	<rip>, %xmm0, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	comisd	%xmm0, %xmm1
               	jae	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rcx
               	leaq	<rip>, %rdx # <addr>
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	addq	$0x18, %rax
               	movupd	<rip>, %xmm3 # <addr>
               	movupd	%xmm3, %xmm4
               	movupd	%xmm4, <rip> # <addr>
               	leaq	0x60(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
